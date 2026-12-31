//! What a host gives to a program before the interpreter runs it.
//!
//! Places have the names that the source uses, such as `params.lights[2]`, so a host needs no offsets.
//! `#n` is the parameter or field with position `n`, counted from zero, because some have no name.

use crate::{Output, Reflected, Runnable};
use slag_base::{List, Map, Meter, Text, text};
use slag_interp::{self as interp, Buffer, Handle, Host, Image, Sampler, Scene};
use slag_ir::{EntryId, EntryParam, Format, GlobalId, GlobalKind, Scalar, TexShape, Type, TypeId};
use slag_layout::reflect::Reflection;
use slag_layout::{Bound as Numbers, LayoutId, Layouts, Shape, Size, Var, VarLayout};

/// The bytes of a value of an interface before those of the value inside. The second half has the number of the type.
const HEADER: u64 = 16;

/// Why something cannot be given to a program.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Misfit {
    /// The program has no such place, or something else is there.
    Wrong(Text),
    Unsupported(Text),
}

type Result<T> = core::result::Result<T, Misfit>;

/// How many elements an array without a length can have here. The memory up to the last one is allocated.
const MAX_ELEMENTS: u64 = 1 << 20;

/// How much memory is allocated for one parameter. The program says how large its types are, and may say anything.
const MAX_BYTES: u64 = 1 << 28;

fn wrong<T>(what: Text) -> Result<T> {
    Err(Misfit::Wrong(what))
}

/// Makes sure that memory reaches up to `end`.
fn extend(memory: &mut List<u8>, end: Option<u64>) -> Result<()> {
    let len = memory.len() as u64;
    match end {
        Some(end) if end <= len => {}
        Some(end) if end <= MAX_BYTES => memory.resize(end as usize, 0),
        _ => {
            return Err(Misfit::Unsupported(
                "more than 256 MiB of memory for a parameter".into(),
            ));
        }
    }
    Ok(())
}

/// A buffer that is bound to a place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Bound {
    pub handle: Handle,
    /// The numbers that its elements consist of, if they are all of one type.
    pub scalar: Option<Scalar>,
}

/// The memory in which a place lies.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Base {
    Param(GlobalId),
    Buffer(Handle),
}

/// Bytes and resources without bytes are counted apart, and something can start with either.
type Key = (Base, u64, u64);

#[derive(Clone, Copy, Debug)]
struct Place {
    base: Base,
    offset: u64,
    /// How many resources without bytes come before it.
    number: u64,
    layout: LayoutId,
}

impl Place {
    fn key(self) -> Key {
        (self.base, self.offset, self.number)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step<'a> {
    Name(&'a str),
    Position(usize),
    Element(u64),
}

impl Step<'_> {
    fn is_name(self) -> bool {
        matches!(self, Step::Name(_))
    }
}

/// Reads a path such as `a.b[1].#2`.
fn steps(path: &str) -> Option<List<Step<'_>>> {
    let mut out = List::new();
    for part in path.split('.') {
        let mut pieces = part.split('[');
        let name = pieces.next()?;
        out.push(match name.strip_prefix('#') {
            Some(n) => Step::Position(n.parse().ok()?),
            None => Step::Name(name),
        });
        for p in pieces {
            out.push(Step::Element(p.strip_suffix(']')?.parse().ok()?));
        }
    }
    Some(out)
}

/// The memory and the resources for one run or several.
pub struct Inputs<'a> {
    program: &'a Runnable,
    reflected: &'a Reflected,
    entry: EntryId,
    /// Everything that has been bound. After a run it has what the program wrote.
    pub host: Host,
    /// The buffers for the contents of constant buffers and parameter blocks, by the place that refers to them.
    contents: Map<Key, Handle>,
    /// The resources at a place. A texture and its sampler can share one.
    bound: Map<Key, Handle>,
    /// What is inside of the values of interfaces that have a type so far.
    /// A struct starts where its first member does, so the layout belongs to the key.
    inside: Map<(Key, LayoutId), LayoutId>,
    /// Counts the resources that the target gives no bytes, as the interpreter does.
    numbers: Numbers,
}

impl<'a> Inputs<'a> {
    /// For the entry point with a position in the request. `None` when the output is not one that can run, or has no such entry point.
    pub fn new(output: &'a Output, entry: u32) -> Option<Inputs<'a>> {
        let program = output.program.as_ref()?;
        Some(Inputs {
            program,
            reflected: output.reflection.as_ref()?,
            entry: program.module.entries.ids().nth(entry as usize)?,
            host: Host::new(),
            contents: Map::new(),
            bound: Map::new(),
            inside: Map::new(),
            numbers: Numbers::default(),
        })
    }

    /// Gives zeros to all plain data that has not been set, as a host does that clears its memory first. Resources stay unbound.
    pub fn clear_rest(&mut self) -> Result<()> {
        for g in self.roots() {
            if let GlobalKind::Specialization(_) = self.program.module.globals[g].kind {
                continue;
            }
            let whole = Place {
                base: Base::Param(g),
                offset: 0,
                number: 0,
                layout: self.layouts().globals[g].layout,
            };
            let p = self.contents(whole)?;
            let is_data = self
                .ty(p)
                .is_some_and(|t| !self.program.module.has_resource(t));
            if p.base == whole.base && is_data {
                let size = self.reflection().layouts.types[p.layout].size();
                // What ends with an array without a length is as long as what the host writes.
                if let Some(size) = size.finite() {
                    extend(self.host.param_memory(g), Some(size))?;
                }
            }
        }
        Ok(())
    }

    /// Runs the entry point.
    pub fn run(
        &mut self,
        groups: [u32; 3],
        options: &interp::Options,
        meter: &mut Meter,
    ) -> core::result::Result<interp::Report, interp::Fault> {
        let special = self.program.specialize(&self.host)?;
        let program = special.as_ref().unwrap_or(self.program);
        let program = program.prepare_for(options.wave)?;
        interp::dispatch(&program, self.entry, groups, &mut self.host, options, meter)
    }

    /// Writes plain data, such as the fields of a constant buffer, or the value of a specialization constant.
    pub fn set(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        let p = self.find(path)?;
        if let Base::Param(g) = p.base
            && let GlobalKind::Specialization(number) = self.program.module.globals[g].kind
        {
            let m = &self.program.module;
            let scalar = m.ty(m.globals[g].ty).scalar();
            let size = scalar.map_or(0, |s| s.bits().div_ceil(8) as usize);
            // Vulkan and C have a `bool` of another size each.
            let is_wide_bool = scalar == Some(Scalar::Bool) && bytes.len() == 4;
            if bytes.len() != size && !is_wide_bool {
                return wrong(text!("'{path}' takes {size} bytes and got {}", bytes.len()));
            }
            let mut bits = [0; 8];
            bits[..bytes.len()].copy_from_slice(bytes);
            self.host.specialize(number, u64::from_le_bytes(bits));
            return Ok(());
        }
        let p = self.enter(p)?;
        self.write(p, bytes)
    }

    /// Says which type the value of an interface has. Paths then lead to what is in a value of that type.
    ///
    /// A structured buffer without any memory gets some that grows with the elements that paths name.
    pub fn object(&mut self, path: &str, ty: &str) -> Result<()> {
        let p = self.find(path)?;
        if let Shape::Buffer { .. } = self.shape(p) {
            if !self.contents.contains_key(&p.key()) {
                let handle = self.host.add_buffer(&[]);
                self.bind(p, handle)?;
                self.contents.insert(p.key(), handle);
            }
            return Ok(());
        }
        let p = self.contents(p)?;
        let reflection = self.reflection();
        let Some(Type::Struct(s)) = self.ty(p).map(|t| self.program.module.types.get(t)) else {
            return Ok(());
        };
        let Some(choices) = &reflection.structs[s].choices else {
            return Ok(());
        };
        let known = choices
            .iter()
            .find(|c| self.reflected.names.get(c.name) == ty);
        let found = known.and_then(|c| Some((c.number, reflection.layouts.inside(c.ty)?)));
        let Some((number, layout)) = found else {
            return wrong(text!("a value of type '{ty}' cannot be at '{path}'"));
        };
        self.write(p, &[0; HEADER as usize])?;
        let at = Place {
            offset: p.offset + HEADER / 2,
            ..p
        };
        self.write(at, &number.to_le_bytes())?;
        self.inside.insert((p.key(), p.layout), layout);
        Ok(())
    }

    /// Binds a new buffer, or sets a pointer to it.
    ///
    /// A typed buffer stores its texels in `format`, or without one in the way that its type says.
    pub fn buffer(
        &mut self,
        path: &str,
        bytes: &[u8],
        counter: u32,
        format: Option<Format>,
    ) -> Result<Bound> {
        let p = self.find(path)?;
        let types = &self.program.module.types;
        let ty = self.ty(p).map(|t| types.get(t));
        let (handle, elem) = match ty {
            Some(Type::Texture(t)) => {
                let format = match format {
                    Some(f) => f,
                    None => format_for(types.get(t.elem))?,
                };
                let Some(image) = texels(format, bytes) else {
                    return wrong(text!("'{path}' has no texels"));
                };
                (self.host.add_image(image), Some(t.elem))
            }
            Some(Type::StructuredBuffer { elem, .. }) => (self.host.add_buffer(bytes), Some(elem)),
            _ => (self.host.add_buffer(bytes), None),
        };
        if let Some(Buffer { counter: c, .. }) = self.host.buffer_mut(handle) {
            *c = counter;
        }
        match ty {
            // A program can also keep an address as a number.
            Some(Type::Ptr { .. } | Type::Scalar(Scalar::U64)) => {
                let address = self.host.address(handle);
                self.write(p, &address.to_le_bytes())?;
            }
            _ => self.put(p, handle)?,
        }
        self.contents.insert(p.key(), handle);
        self.bound.insert(p.key(), handle);
        Ok(Bound {
            handle,
            scalar: elem.and_then(|t| types.get(t).scalar()),
        })
    }

    pub fn texture(&mut self, path: &str, image: Image) -> Result<Handle> {
        let p = self.find(path)?;
        let texture = self.host.add_image(image);
        self.bind(p, texture)?;
        Ok(texture)
    }

    /// Binds a sampler. A parameter that holds a texture and a sampler keeps the texture.
    pub fn sampler(&mut self, path: &str, sampler: Sampler) -> Result<Handle> {
        let p = self.find(path)?;
        let sampler = self.host.add_sampler(sampler);
        let texture = self.bound.get(&p.key()).copied();
        self.bind(p, texture.map_or(sampler, |t| t.with_sampler(sampler)))?;
        Ok(sampler)
    }

    /// Binds an acceleration structure.
    pub fn scene(&mut self, path: &str, scene: Scene) -> Result<Handle> {
        let p = self.find(path)?;
        let models = scene.models.len();
        let mut all = scene.instances.iter().enumerate();
        if let Some((k, i)) = all.find(|(_, i)| i.model as usize >= models) {
            let model = i.model;
            return wrong(text!(
                "instance {k} of '{path}' shows model {model}, but the scene has {models} models"
            ));
        }
        let scene = self.host.add_scene(scene);
        self.bind(p, scene)?;
        Ok(scene)
    }

    /// The resource that has been bound to a place.
    pub fn bound(&mut self, path: &str) -> Result<Option<Handle>> {
        let p = self.find(path)?;
        Ok(self.bound.get(&p.key()).copied())
    }

    /// Writes the address of the buffer at `target` into the buffer at `path`.
    pub fn point(&mut self, path: &str, offset: u64, target: &str) -> Result<()> {
        let (Some(from), Some(to)) = (self.bound(path)?, self.bound(target)?) else {
            return wrong(text!("'{path}' and '{target}' are not both bound"));
        };
        let place = Place {
            base: Base::Buffer(from),
            offset,
            number: 0,
            layout: LayoutId(0),
        };
        let address = self.host.address(to);
        self.write(place, &address.to_le_bytes())
    }

    /// The contents of a buffer or a texture, also after a run.
    pub fn bytes(&self, h: Handle) -> Option<&[u8]> {
        let buffer = self.host.buffer(h).map(|b| &b.bytes);
        let bytes = buffer.or_else(|| self.host.image(h).map(|i| &i.texels));
        bytes.map(|b| &b[..])
    }

    fn reflection(&self) -> &'a Reflection {
        &self.reflected.reflection
    }
    fn layouts(&self) -> &'a Layouts {
        &self.reflection().layouts
    }
    fn shape(&self, p: Place) -> &'a Shape {
        &self.reflection().layouts.types[p.layout].shape
    }
    /// How many resources without bytes something has.
    fn count(&mut self, id: LayoutId) -> u64 {
        let types = &self.program.module.types;
        self.numbers.count(self.layouts(), types, id)
    }
    fn ty(&self, p: Place) -> Option<TypeId> {
        self.reflection().layouts.types[p.layout].ty
    }

    /// The parameters that have a name: those of the module, then those of the entry point.
    fn roots(&self) -> List<GlobalId> {
        let own = self.program.module.entries[self.entry].params.iter();
        let own = own.filter_map(|p| match *p {
            EntryParam::Uniform(g) => Some(g),
            _ => None,
        });
        self.reflection()
            .params
            .iter()
            .copied()
            .chain(own)
            .collect()
    }

    fn write(&mut self, p: Place, bytes: &[u8]) -> Result<()> {
        let memory = match p.base {
            Base::Param(g) => self.host.param_memory(g),
            Base::Buffer(h) => match self.host.buffer_mut(h) {
                Some(b) => &mut b.bytes,
                None => return Ok(()),
            },
        };
        extend(memory, p.offset.checked_add(bytes.len() as u64))?;
        memory[p.offset as usize..][..bytes.len()].copy_from_slice(bytes);
        Ok(())
    }
    fn bind(&mut self, p: Place, h: Handle) -> Result<()> {
        self.bound.insert(p.key(), h);
        self.put(p, h)
    }
    /// Puts the number of a resource where the program looks for it: into the bytes, or beside them where the target gives it none.
    fn put(&mut self, p: Place, h: Handle) -> Result<()> {
        if !Numbers::is_one(self.layouts(), p.layout) {
            return self.write(p, &h.0.to_le_bytes());
        }
        let Ok(number) = u32::try_from(p.number) else {
            return Err(Misfit::Unsupported(
                "more than 2^32 resources in a parameter".into(),
            ));
        };
        match p.base {
            Base::Param(g) => self.host.bind_number(g, number, h),
            Base::Buffer(b) => {
                if let Some(b) = self.host.buffer_mut(b) {
                    b.bound.insert(number, h);
                }
            }
        }
        Ok(())
    }

    /// Goes from a constant buffer, a parameter block or a value of an interface to what is in it.
    fn enter(&mut self, p: Place) -> Result<Place> {
        let p = self.contents(p)?;
        Ok(match self.inside.get(&(p.key(), p.layout)) {
            Some(&layout) => Place {
                offset: p.offset + HEADER,
                layout,
                ..p
            },
            None => p,
        })
    }
    fn contents(&mut self, mut p: Place) -> Result<Place> {
        while let Shape::Container { contents, .. } = self.shape(p) {
            let layout = self.layouts().in_bytes(contents.layout);
            let buffer = match self.contents.get(&p.key()) {
                Some(&b) => b,
                None => {
                    let size = self.layouts().types[layout].size();
                    let mut bytes = List::new();
                    extend(&mut bytes, Some(size.finite().unwrap_or(0)))?;
                    let h = self.host.add_buffer(&bytes);
                    self.put(p, h)?;
                    self.contents.insert(p.key(), h);
                    h
                }
            };
            p = Place {
                base: Base::Buffer(buffer),
                offset: 0,
                number: 0,
                layout,
            };
        }
        Ok(p)
    }

    /// An element of a structured buffer, which grows when it is too short.
    fn element(&mut self, p: Place, elem: LayoutId, i: u64) -> Result<Option<Place>> {
        let Some(&handle) = self.contents.get(&p.key()) else {
            return Ok(None);
        };
        let stride = match self.reflection().layouts.types[elem].step() {
            // What ends with an array without a length fills the whole buffer, so there is only the first one.
            Size::UNBOUNDED => (i == 0).then_some(0),
            size => size.finite(),
        };
        let (Some(stride), Some(buffer)) = (stride, self.host.buffer_mut(handle)) else {
            return Ok(None);
        };
        let end = i.checked_add(1).and_then(|n| stride.checked_mul(n));
        extend(&mut buffer.bytes, end)?;
        Ok(Some(Place {
            base: Base::Buffer(handle),
            offset: stride * i,
            number: self.count(elem).saturating_mul(i),
            layout: elem,
        }))
    }

    fn array_element(&mut self, p: Place, i: u64, elem: LayoutId, stride: u64) -> Option<Place> {
        let len = match self.ty(p).map(|t| self.program.module.types.get(t)) {
            Some(Type::Array { len, .. } | Type::CoopVec { len, .. }) => len as u64,
            _ => MAX_ELEMENTS,
        };
        let each = self.count(elem);
        (i < len).then_some(Place {
            offset: p.offset.saturating_add(i.saturating_mul(stride)),
            number: p.number.saturating_add(i.saturating_mul(each)),
            layout: elem,
            ..p
        })
    }

    /// A component of a vector. Nothing asks for its layout.
    fn component(&self, p: Place, i: u64, stride: u64) -> Option<Place> {
        let width = self.program.module.types.get(self.ty(p)?).width()?;
        (i < width as u64).then_some(Place {
            offset: p.offset + i * stride,
            ..p
        })
    }

    /// The field with this name or position, also when a struct inherits it.
    fn field(&mut self, p: Place, step: Step) -> Option<Place> {
        let Shape::Struct(fields) = self.shape(p) else {
            return None;
        };
        let names = &self.reflected.names;
        let structs = &self.reflection().structs;
        let name_of = |v: &VarLayout| match v.var {
            Var::Field(s, i) => structs[s].fields[i as usize].name.map(|n| names.get(n)),
            _ => None,
        };
        let at = match step {
            Step::Position(n) => (n < fields.len()).then_some(n),
            Step::Name(name) => fields.iter().position(|v| name_of(v) == Some(name)),
            Step::Element(_) => return None,
        };
        if let Some(at) = at {
            return Some(self.nth_field(p, fields, at));
        }
        let bases = fields.iter().enumerate();
        let bases = bases.filter(|(_, v)| name_of(v) == Some("$base") && step.is_name());
        bases.map(|(k, _)| k).find_map(|k| {
            let base = self.nth_field(p, fields, k);
            self.field(base, step)
        })
    }
    fn nth_field(&mut self, p: Place, fields: &[VarLayout], k: usize) -> Place {
        let types = &self.program.module.types;
        let before = self.numbers.before(self.layouts(), types, &fields[..k]);
        Place {
            offset: p.offset + fields[k].bytes().finite().unwrap_or(0),
            number: p.number.saturating_add(before),
            layout: fields[k].layout,
            ..p
        }
    }

    fn find(&mut self, path: &str) -> Result<Place> {
        let Some(steps) = steps(path) else {
            return wrong(text!("'{path}' is not a path"));
        };
        let roots = self.roots();
        let mut steps = steps.iter().copied();
        let first = match steps.next() {
            Some(Step::Position(n)) => roots.get(n).copied(),
            Some(Step::Name(name)) => roots.iter().copied().find(|&g| {
                let known = self.reflection().globals[g].name;
                known.is_some_and(|n| self.reflected.names.get(n) == name)
            }),
            _ => None,
        };
        let Some(g) = first else {
            return wrong(text!("the shader has no parameter for '{path}'"));
        };
        let mut p = Place {
            base: Base::Param(g),
            offset: 0,
            number: 0,
            layout: self.layouts().globals[g].layout,
        };
        for step in steps {
            p = self.enter(p)?;
            let next = match (step, self.shape(p)) {
                (Step::Element(i), Shape::Array { elem, stride }) => {
                    self.array_element(p, i, *elem, *stride)
                }
                (Step::Position(i), Shape::Array { elem, stride }) => {
                    self.array_element(p, i as u64, *elem, *stride)
                }
                (Step::Position(i), Shape::Vector { stride }) => {
                    self.component(p, i as u64, *stride)
                }
                (Step::Element(i), Shape::Vector { stride }) => self.component(p, i, *stride),
                (Step::Position(i), &Shape::Buffer { elem }) => self.element(p, elem, i as u64)?,
                (Step::Element(i), &Shape::Buffer { elem }) => self.element(p, elem, i)?,
                (step, _) => self.field(p, step),
            };
            p = match next {
                Some(p) => p,
                None => return wrong(text!("the shader has nothing at '{path}'")),
            };
        }
        Ok(p)
    }
}

/// The format in which a typed buffer stores what its type says.
fn format_for(t: Type) -> Result<Format> {
    let (Some(scalar), Some(width)) = (t.scalar(), t.width()) else {
        return Err(Misfit::Unsupported("a typed buffer of this type".into()));
    };
    let channels = ["r", "rg", "rgb", "rgba"][width as usize - 1];
    let numbers = match scalar {
        s if s.is_float() => "f",
        s if s.is_signed() => "i",
        _ => "ui",
    };
    let name = text!("{channels}{}{numbers}", scalar.bits());
    let unknown = || Misfit::Unsupported(text!("a typed buffer with the format '{name}'"));
    Format::from_name(&name).ok_or_else(unknown)
}

/// A row of texels with these bytes. What is left after the last whole texel is not used.
fn texels(format: Format, bytes: &[u8]) -> Option<Image> {
    let row = |n: u32| Image::new(TexShape::Buffer, format, [n, 1, 1], 1, 1, 1);
    let one = row(1)?.texels.len();
    let mut image = row(u32::try_from(bytes.len() / one).ok()?)?;
    let used = image.texels.len();
    image.texels.copy_from_slice(&bytes[..used]);
    Some(image)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_has_names_positions_and_elements() {
        assert_eq!(
            steps("a.b[1][2].#3").as_deref(),
            Some(
                &[
                    Step::Name("a"),
                    Step::Name("b"),
                    Step::Element(1),
                    Step::Element(2),
                    Step::Position(3)
                ][..]
            )
        );
        assert!(steps("a[").is_none() && steps("#x").is_none());
    }
}
