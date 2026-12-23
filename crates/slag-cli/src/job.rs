//! Runs a compute shader in the interpreter with the inputs of a job file, and prints its output buffers.
//!
//! `slag-conformance` writes the files and describes their format.

use slag::base::Meter;
use slag::interp::{self, Buffer, Handle, Host, Image, Sampler, Texel};
use slag::ir::{EntryParam, Format, GlobalId, Scalar, TexShape, Type, TypeId};
use slag::layout::reflect::Reflection;
use slag::layout::{LayoutId, Shape, Var};
use slag::{Output, Reflected, Runnable};
use std::collections::HashMap;
use std::fmt::Write;

/// Why a job did not come to its end.
pub enum Failure {
    /// The file asks for something that is not implemented yet.
    Unsupported(String),
    /// The file is wrong, or does not fit the shader.
    Wrong(String),
    Fault(interp::Fault),
}

type Result<T> = std::result::Result<T, Failure>;

fn wrong<T>(what: impl Into<String>) -> Result<T> {
    Err(Failure::Wrong(what.into()))
}

/// What a line of the file does to one parameter.
#[derive(Debug, PartialEq)]
enum Input {
    Buffer {
        counter: u32,
        format: Option<String>,
        is_output: bool,
        words: Vec<u32>,
    },
    /// The address of another buffer goes into this one.
    Address {
        word: usize,
        target: String,
    },
    Data(Vec<u32>),
    Texture {
        shape: TexShape,
        layers: u32,
        size: u32,
        levels: u32,
        samples: u32,
        format: String,
    },
    Texels {
        layer: u32,
        level: u32,
        words: Vec<u32>,
    },
    Sampler {
        is_point: bool,
        compares: bool,
    },
}

#[derive(Debug, Default, PartialEq)]
pub struct Job {
    entry: String,
    groups: [u32; 3],
    /// The generic arguments of the entry point.
    types: Vec<String>,
    inputs: Vec<(String, Input)>,
}

impl Job {
    pub fn read(text: &str) -> Result<Job> {
        let mut lines = text.lines();
        if lines.next() != Some("slag-job 1") {
            return wrong("the job file does not start with 'slag-job 1'");
        }
        let mut job = Job::default();
        for line in lines {
            let mut words = Words {
                line,
                rest: line.split(' '),
            };
            let kind = words.next()?;
            let first = words.next()?.to_string();
            let input = match kind {
                "entry" => {
                    job.entry = first;
                    continue;
                }
                "dispatch" => {
                    job.groups = [parse(line, &first)?, words.number()?, words.number()?];
                    continue;
                }
                "entry-type" => {
                    job.types.push(first);
                    continue;
                }
                // Everything that is known when the program is made is available anyway.
                "conformance" | "object" => continue,
                "buffer" => {
                    // The size follows from the words, and the stride from the type.
                    let (_stride, _count) = (words.next()?, words.next()?);
                    Input::Buffer {
                        counter: words.optional()?.unwrap_or("0").parse().unwrap_or(0),
                        format: words.optional()?.map(str::to_string),
                        is_output: words.next()? == "out",
                        words: words.all()?,
                    }
                }
                "address" => Input::Address {
                    word: words.number()? as usize,
                    target: words.next()?.to_string(),
                },
                "data" => Input::Data(words.all()?),
                "texture" => {
                    let shape = words.next()?;
                    let _access = words.next()?;
                    let known = TexShape::ALL.into_iter().find(|s| s.name() == shape);
                    let Some(shape) = known else {
                        return wrong(format!("no shape '{shape}'"));
                    };
                    let layers = match words.optional()? {
                        Some(n) => parse(line, n)?,
                        None if shape == TexShape::Cube => 6,
                        None => 1,
                    };
                    Input::Texture {
                        shape,
                        layers,
                        size: words.number()?,
                        levels: words.number()?,
                        samples: words.number()?,
                        format: words.next()?.to_string(),
                    }
                }
                "texels" => Input::Texels {
                    layer: words.number()?,
                    level: words.number()?,
                    words: words.all()?,
                },
                "sampler" => Input::Sampler {
                    is_point: words.next()? == "point",
                    compares: words.next()? == "compare",
                },
                _ => return Err(Failure::Unsupported(format!("'{kind}' in a job"))),
            };
            job.inputs.push((first, input));
        }
        Ok(job)
    }

    /// The entry point as the request names it.
    pub fn entry(&self) -> String {
        match &self.types[..] {
            [] => self.entry.clone(),
            types => format!("{}<{}>", self.entry, types.join(",")),
        }
    }

    /// Runs the program that the session made for the interpreter. Gives what the standard output has to hold.
    pub fn run(&self, output: &Output) -> Result<String> {
        let (Some(program), Some(reflected)) = (&output.program, &output.reflection) else {
            return wrong("there is no program to run");
        };
        let mut memory = Memory::new(program, reflected);
        let mut outputs = Vec::new();
        for (path, input) in &self.inputs {
            memory.put(path, input, &mut outputs)?;
        }
        let mut host = memory.host;
        let ready = program.prepare().map_err(Failure::Fault)?;
        let Some((entry, _)) = program.module.entries.iter().next() else {
            return wrong("the program has no entry point");
        };
        let (options, mut meter) = (interp::Options::default(), Meter::unlimited());
        let report = interp::dispatch(&ready, entry, self.groups, &mut host, &options, &mut meter)
            .map_err(Failure::Fault)?;
        let mut text = report.text.as_str().to_string();
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        for o in outputs {
            let bytes = match (host.buffer(o.handle), host.image(o.handle)) {
                (Some(b), _) => &b.bytes,
                (_, Some(i)) => &i.texels,
                _ => return wrong(format!("'{}' is no longer there", o.path)),
            };
            let scalar = o.scalar.map_or("-", scalar_name);
            let _ = write!(text, "output {} {scalar}", o.path);
            for word in bytes.chunks(4) {
                let mut whole = [0; 4];
                whole[..word.len()].copy_from_slice(word);
                let _ = write!(text, " {:x}", u32::from_le_bytes(whole));
            }
            text.push('\n');
        }
        Ok(text)
    }
}

/// The words of one line.
struct Words<'a> {
    line: &'a str,
    rest: std::str::Split<'a, char>,
}

fn parse(line: &str, word: &str) -> Result<u32> {
    word.parse()
        .or_else(|_| wrong(format!("'{word}' is not a number in '{line}'")))
}

impl<'a> Words<'a> {
    fn next(&mut self) -> Result<&'a str> {
        let next = self.rest.next();
        next.map_or_else(|| wrong(format!("'{}' is too short", self.line)), Ok)
    }
    /// `None` for `-`.
    fn optional(&mut self) -> Result<Option<&'a str>> {
        Ok(Some(self.next()?).filter(|w| *w != "-"))
    }
    fn number(&mut self) -> Result<u32> {
        let word = self.next()?;
        parse(self.line, word)
    }
    /// The rest of the line, which holds 32-bit words.
    fn all(&mut self) -> Result<Vec<u32>> {
        let read = |w: &str| {
            u32::from_str_radix(w, 16)
                .or_else(|_| wrong(format!("'{w}' is not a word in '{}'", self.line)))
        };
        self.rest.by_ref().map(read).collect()
    }
}

fn scalar_name(s: Scalar) -> &'static str {
    match s {
        Scalar::I32 => "int32_t",
        Scalar::U32 => "uint32_t",
        s => s.name(),
    }
}

/// The memory in which a place lies.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Base {
    Param(GlobalId),
    /// The number of a buffer.
    Buffer(u64),
}

#[derive(Clone, Copy, Debug)]
struct Place {
    base: Base,
    offset: u64,
    layout: LayoutId,
}

/// A buffer that is printed after the run.
struct Printed {
    path: String,
    handle: Handle,
    scalar: Option<Scalar>,
}

/// One step of a path.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step<'a> {
    Name(&'a str),
    /// The field or parameter with this position.
    Position(usize),
    Element(u64),
}

/// Reads a path such as `a.b[1].#2`.
fn steps(path: &str) -> Result<Vec<Step<'_>>> {
    let bad = || Failure::Wrong(format!("'{path}' is not a path"));
    let mut out = Vec::new();
    for part in path.split('.') {
        let mut pieces = part.split('[');
        let name = pieces.next().ok_or_else(bad)?;
        out.push(match name.strip_prefix('#') {
            Some(n) => Step::Position(n.parse().map_err(|_| bad())?),
            None => Step::Name(name),
        });
        for p in pieces {
            let index = p.strip_suffix(']').and_then(|n| n.parse().ok());
            out.push(Step::Element(index.ok_or_else(bad)?));
        }
    }
    Ok(out)
}

/// Fills the memory of the parameters, whose layout the reflection knows.
struct Memory<'a> {
    program: &'a Runnable,
    reflected: &'a Reflected,
    host: Host,
    /// The buffers made for the contents of constant buffers and parameter blocks, by the place that refers to them.
    contents: HashMap<(Base, u64), u64>,
    /// The textures and samplers at a place, because one parameter can hold both.
    bound: HashMap<(Base, u64), Handle>,
}

impl<'a> Memory<'a> {
    fn new(program: &'a Runnable, reflected: &'a Reflected) -> Self {
        Memory {
            program,
            reflected,
            host: Host::new(),
            contents: HashMap::new(),
            bound: HashMap::new(),
        }
    }
    fn reflection(&self) -> &'a Reflection {
        &self.reflected.reflection
    }
    fn shape(&self, p: Place) -> &'a Shape {
        &self.reflection().layouts.types[p.layout].shape
    }
    fn ty(&self, p: Place) -> Option<TypeId> {
        self.reflection().layouts.types[p.layout].ty
    }

    /// The parameters that a job can name: those of the module, then those of the entry point.
    fn roots(&self) -> Vec<GlobalId> {
        let entries = self.program.module.entries.iter();
        let own = entries.flat_map(|(_, e)| e.params.iter()).filter_map(|p| {
            let EntryParam::Uniform(g) = *p else {
                return None;
            };
            Some(g)
        });
        let all = self.reflection().params.iter().copied();
        all.chain(own).collect()
    }

    fn write(&mut self, p: Place, bytes: &[u8]) {
        let at = p.offset as usize;
        match p.base {
            Base::Param(g) => self.host.set(g, at, bytes),
            Base::Buffer(h) => {
                if let Some(b) = self.host.buffer_mut(Handle(h)) {
                    if b.bytes.len() < at + bytes.len() {
                        b.bytes.resize(at + bytes.len(), 0);
                    }
                    b.bytes[at..at + bytes.len()].copy_from_slice(bytes);
                }
            }
        }
    }
    fn bind(&mut self, p: Place, h: Handle) {
        self.write(p, &h.0.to_le_bytes());
    }

    /// Goes from a constant buffer or parameter block to what is in it.
    fn enter(&mut self, mut p: Place) -> Place {
        while let Shape::Container { contents, .. } = self.shape(p) {
            let key = (p.base, p.offset);
            let buffer = match self.contents.get(&key) {
                Some(&b) => b,
                None => {
                    let size = &self.reflection().layouts.types[contents.layout].size();
                    let bytes = vec![0; size.finite().unwrap_or(0) as usize];
                    let h = self.host.add_buffer(&bytes);
                    self.bind(p, h);
                    self.contents.insert(key, h.0);
                    h.0
                }
            };
            p = Place {
                base: Base::Buffer(buffer),
                offset: 0,
                layout: contents.layout,
            };
        }
        p
    }

    /// The field with this name or position, also when a struct inherits it.
    fn field(&self, p: Place, step: Step) -> Option<Place> {
        let Shape::Struct(fields) = self.shape(p) else {
            return None;
        };
        let name_of = |var: Var| match var {
            Var::Field(s, i) => {
                let name = self.reflection().structs[s].fields[i as usize].name;
                name.map(|n| self.reflected.names.get(n))
            }
            _ => None,
        };
        let place = |v: &slag::layout::VarLayout| Place {
            offset: p.offset + v.bytes().finite().unwrap_or(0),
            layout: v.layout,
            ..p
        };
        match step {
            Step::Position(n) => fields.get(n).map(place),
            Step::Name(name) => {
                let own = fields.iter().find(|v| name_of(v.var) == Some(name));
                own.map(place).or_else(|| {
                    let bases = fields.iter().filter(|v| name_of(v.var) == Some("$base"));
                    bases.map(place).find_map(|b| self.field(b, step))
                })
            }
            Step::Element(_) => None,
        }
    }

    fn find(&mut self, path: &str) -> Result<Place> {
        let mut steps = steps(path)?.into_iter();
        let roots = self.roots();
        let first = match steps.next() {
            Some(Step::Position(n)) => roots.get(n).copied(),
            Some(Step::Name(name)) => roots.iter().copied().find(|&g| {
                let known = self.reflection().globals[g].name;
                known.is_some_and(|n| self.reflected.names.get(n) == name)
            }),
            _ => None,
        };
        let Some(g) = first else {
            return wrong(format!("the shader has no parameter for '{path}'"));
        };
        let mut p = Place {
            base: Base::Param(g),
            offset: 0,
            layout: self.reflection().layouts.globals[g].layout,
        };
        for step in steps {
            p = self.enter(p);
            let next = match (step, self.shape(p)) {
                (Step::Element(i), Shape::Array { elem, stride }) => Some(Place {
                    offset: p.offset + i * stride,
                    layout: *elem,
                    ..p
                }),
                // Nothing asks for the layout of a component.
                (Step::Position(i), Shape::Vector { stride }) => Some(Place {
                    offset: p.offset + i as u64 * stride,
                    ..p
                }),
                (step, _) => self.field(p, step),
            };
            p = match next {
                Some(p) => p,
                None => return wrong(format!("the shader has nothing at '{path}'")),
            };
        }
        Ok(p)
    }

    fn put(&mut self, path: &str, input: &Input, outputs: &mut Vec<Printed>) -> Result<()> {
        let p = self.find(path)?;
        let key = (p.base, p.offset);
        let ty = self.ty(p).map(|t| (t, self.program.module.types.get(t)));
        match input {
            Input::Data(words) => {
                let p = self.enter(p);
                self.write(p, &bytes_of(words));
            }
            Input::Address { word, target } => {
                let target = self.find(target)?;
                let (Some(&from), Some(&to)) = (
                    self.bound.get(&key),
                    self.bound.get(&(target.base, target.offset)),
                ) else {
                    return wrong(format!("'{path}' and what it points to are not buffers"));
                };
                let place = Place {
                    base: Base::Buffer(from.0),
                    offset: *word as u64 * 4,
                    layout: p.layout,
                };
                let address = self.host.address(to);
                self.write(place, &address.to_le_bytes());
            }
            Input::Buffer {
                counter,
                format,
                is_output,
                words,
            } => {
                let bytes = bytes_of(words);
                let types = &self.program.module.types;
                let (handle, elem) = match ty {
                    Some((_, Type::Texture(t))) => {
                        let format = match format {
                            Some(f) => format_of(f)?,
                            None => format_for(types.get(t.elem))?,
                        };
                        let texels = texel_count(format, bytes.len());
                        let image = Image::new(TexShape::Buffer, format, [texels, 1, 1], 1, 1, 1);
                        let Some(mut image) = image else {
                            return wrong(format!("'{path}' has no texels"));
                        };
                        let used = bytes.len().min(image.texels.len());
                        image.texels[..used].copy_from_slice(&bytes[..used]);
                        (self.host.add_image(image), Some(t.elem))
                    }
                    Some((_, Type::StructuredBuffer { elem, .. })) => {
                        (self.host.add_buffer(&bytes), Some(elem))
                    }
                    Some((_, Type::Ptr { to, .. })) => (self.host.add_buffer(&bytes), Some(to)),
                    _ => (self.host.add_buffer(&bytes), None),
                };
                if let Some(Buffer { counter: c, .. }) = self.host.buffer_mut(handle) {
                    *c = *counter;
                }
                match ty {
                    Some((_, Type::Ptr { .. })) => {
                        let address = self.host.address(handle);
                        self.write(p, &address.to_le_bytes());
                    }
                    _ => self.bind(p, handle),
                }
                self.contents.insert(key, handle.0);
                self.bound.insert(key, handle);
                if *is_output {
                    outputs.push(Printed {
                        path: path.to_string(),
                        handle,
                        scalar: elem.and_then(|t| types.get(t).scalar()),
                    });
                }
            }
            Input::Texture {
                shape,
                layers,
                size,
                levels,
                samples,
                format,
            } => {
                let used = shape.texel_coords() as usize;
                let size = [0, 1, 2].map(|axis| if axis < used { *size } else { 1 });
                let format = format_of(format)?;
                let image = Image::new(*shape, format, size, *layers, *levels, *samples);
                let Some(image) = image else {
                    return wrong(format!("the texture at '{path}' cannot exist"));
                };
                let handle = self.host.add_image(image);
                self.bind_part(p, handle, false);
            }
            Input::Texels {
                layer,
                level,
                words,
            } => {
                let image = self.bound.get(&key).copied();
                let Some(image) = image.and_then(|h| self.host.image_mut(h)) else {
                    return wrong(format!("there is no texture at '{path}'"));
                };
                fill(image, *layer, *level, words);
            }
            Input::Sampler { is_point, compares } => {
                let filter = match is_point {
                    true => interp::Filter::Nearest,
                    false => interp::Filter::Linear,
                };
                let sampler = Sampler {
                    min: filter,
                    mag: filter,
                    mip: filter,
                    compare: match compares {
                        true => interp::Compare::Less,
                        false => interp::Compare::Never,
                    },
                    ..Sampler::default()
                };
                let handle = self.host.add_sampler(sampler);
                self.bind_part(p, handle, true);
            }
        }
        Ok(())
    }

    /// Binds a texture or a sampler, and keeps the other one that the same parameter may already have.
    fn bind_part(&mut self, p: Place, h: Handle, is_sampler: bool) {
        let old = self.bound.get(&(p.base, p.offset)).copied();
        let both = match (old, is_sampler) {
            (Some(texture), true) => texture.with_sampler(h),
            _ => h,
        };
        self.bound.insert((p.base, p.offset), both);
        self.bind(p, both);
    }
}

fn bytes_of(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

/// The format with a name such as `RGBA16Float`.
fn format_of(name: &str) -> Result<Format> {
    let start = name.find(|c: char| c.is_ascii_digit()).unwrap_or(0);
    let digits = name[start..].find(|c: char| !c.is_ascii_digit());
    let end = start + digits.unwrap_or(0);
    let channels = match &name[..start] {
        "D" => "r".to_string(),
        "BGRA" => "rgba".to_string(),
        c => c.to_ascii_lowercase(),
    };
    let numbers = match name[end..].trim_start_matches('_') {
        "Float" | "FLOAT" => "f",
        "Uint" | "UINT" => "ui",
        "Sint" | "SINT" => "i",
        _ => "",
    };
    let own = format!("{channels}{}{numbers}", &name[start..end]);
    Format::from_name(&own).ok_or_else(|| Failure::Unsupported(format!("the format '{name}'")))
}

/// The format in which a typed buffer stores what its type says.
fn format_for(t: Type) -> Result<Format> {
    let (Some(scalar), Some(width)) = (t.scalar(), t.width()) else {
        return Err(Failure::Unsupported("a typed buffer of this type".into()));
    };
    let channels = ["r", "rg", "rgb", "rgba"][width as usize - 1];
    let numbers = match scalar {
        s if s.is_float() => "f",
        s if s.is_signed() => "i",
        _ => "ui",
    };
    let name = format!("{channels}{}{numbers}", scalar.bits());
    Format::from_name(&name)
        .ok_or_else(|| Failure::Unsupported(format!("a typed buffer with the format '{name}'")))
}

fn texel_count(f: Format, bytes: usize) -> u32 {
    let one = Image::new(TexShape::Buffer, f, [1, 1, 1], 1, 1, 1);
    let size = one.map_or(1, |i| i.texels.len());
    (bytes / size) as u32
}

/// Writes one level of a texture, whose words come in the order channel, x, y, z.
fn fill(image: &mut Image, layer: u32, level: u32, words: &[u32]) {
    let size = image.level_size(level);
    let texels = size.iter().product::<u32>() as usize;
    let is_wide = image.format.name().starts_with("r64");
    let channels = (words.len() / texels) >> is_wide as u32;
    let mut rest = words.iter().map(|&w| w as u64);
    let is_signed = image.class() == interp::Class::Sint;
    for z in 0..size[2] {
        for y in 0..size[1] {
            for x in 0..size[0] {
                let mut value = [0; 4];
                for v in value.iter_mut().take(channels) {
                    let low = rest.next().unwrap_or(0);
                    *v = match (is_wide, is_signed) {
                        (true, _) => low | rest.next().unwrap_or(0) << 32,
                        (false, true) => low as u32 as i32 as i64 as u64,
                        (false, false) => low,
                    };
                }
                let at = Texel {
                    level,
                    layer,
                    at: [x, y, z],
                    sample: 0,
                };
                image.write(at, value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_has_names_positions_and_elements() {
        let path = steps("a.b[1][2].#3").ok().unwrap();
        assert_eq!(
            path,
            [
                Step::Name("a"),
                Step::Name("b"),
                Step::Element(1),
                Step::Element(2),
                Step::Position(3)
            ]
        );
        assert!(steps("a[").is_err() && steps("#x").is_err());
    }

    #[test]
    fn formats_have_the_names_of_the_test_host() {
        let name = |s: &str| format_of(s).ok().map(Format::name);
        assert_eq!(name("RGBA16Float"), Some("rgba16f"));
        assert_eq!(name("D32Float"), Some("r32f"));
        assert_eq!(name("BGRA8Unorm"), Some("rgba8"));
        assert_eq!(name("R64Uint"), Some("r64ui"));
        assert_eq!(name("RGB32Float"), None);
    }
}
