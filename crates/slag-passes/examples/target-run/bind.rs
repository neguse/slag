//! Gives a program the resources of a plan, at the places that its bindings name.

use slag_base::Names;
use slag_interp::{Handle, Host, Image};
use slag_ir::*;
use std::collections::{BTreeMap, BTreeSet};

use crate::plan::{Link, Plan, Slot, Thing};
use crate::{Stop, lacking, wrong};

pub struct Bound {
    pub host: Host,
    handles: BTreeMap<String, Handle>,
    /// The buffers whose hidden counters have a buffer of their own in the plan.
    counters: Vec<(Handle, Handle)>,
}

/// An element of a parameter, and the names that the plan has for what belongs there.
type Found = Vec<(u32, Vec<String>)>;

/// Makes everything in the plan, and binds what the entry point uses.
///
/// Fails when the plan has nothing for one of the parameters. Reading zeros instead would look like a result.
pub fn bind(
    plan: &Plan,
    m: &Module<Target>,
    entry: EntryId,
    lang: Lang,
    names: &Names,
) -> Result<Bound, Stop> {
    let mut bound = made(plan)?;
    let (funcs, globals) = m.reached([m.entries[entry].func]);
    let counted = counted(m, funcs.iter().copied())?;
    for &id in globals.iter() {
        let g = &m.globals[id];
        match g.kind {
            GlobalKind::Param | GlobalKind::Heap => {}
            // The program itself has these, and the interpreter gives the inputs of a stage.
            GlobalKind::Static
            | GlobalKind::Shared
            | GlobalKind::Const
            | GlobalKind::Specialization(_)
            | GlobalKind::Input
            | GlobalKind::Output => continue,
        }
        let name = names.get(g.name);
        let (one, len) = one_of(m, g.ty);
        if lang == Lang::Wgsl && len != Some(1) && matches!(one, Type::ConstantBuffer { .. }) {
            return Err(lacking("several constant buffers in one binding"));
        }
        let found = found(plan, m, g).map_err(|stop| about(name, stop))?;
        let mut is_bound = false;
        for (element, things) in found {
            if len.is_some_and(|len| element >= len) {
                continue;
            }
            let Some(handle) = bound.handle(plan, one, &things)? else {
                continue;
            };
            is_bound = true;
            let offset = element as usize * room(one)?;
            bound.host.bind(id, offset, handle);
            if counted.contains(&id) {
                let counter = counter(plan, g, element, &things, lang)?;
                bound.count(plan, handle, counter, name)?;
            }
        }
        if !is_bound {
            let what = format!(
                "nothing is bound to '{name}', which is at {}",
                places(&g.bindings)
            );
            return Err(Stop::Failed(what));
        }
    }
    Ok(bound)
}

impl Bound {
    /// What a buffer of the plan holds after the run.
    pub fn bytes(&self, plan: &Plan, name: &str) -> Result<Vec<u8>, Stop> {
        let handle = self.handles.get(name).copied().unwrap_or_default();
        let Some(buffer) = self.host.buffer(handle) else {
            return Err(wrong(format!("'{name}' is no buffer that can be shown")));
        };
        for (counted, counter) in &self.counters {
            if *counter == handle {
                let count = self.host.buffer(*counted).map_or(0, |b| b.counter);
                return Ok(count.to_le_bytes().to_vec());
            }
        }
        let mut bytes = buffer.bytes.to_vec();
        for (view, thing) in &plan.things {
            if let Thing::View { buffer, .. } = thing
                && buffer == name
                && let Some(image) = self.handles.get(view).and_then(|h| self.host.image(*h))
            {
                // The interpreter keeps texels for themselves, and nobody writes to one buffer in both ways.
                bytes[..image.texels.len()].copy_from_slice(&image.texels);
            }
        }
        Ok(bytes)
    }
    /// What the interpreter gets for these things of the plan, or nothing when none of them is of this type.
    fn handle(&self, plan: &Plan, ty: Type, things: &[String]) -> Result<Option<Handle>, Stop> {
        let mut own = None;
        let mut sampler = None;
        for name in things {
            let handle = self.handles.get(name).copied();
            let place = match (ty, plan.thing(name)?) {
                (Type::Texture(t), Thing::Sampler(_)) if t.combined => &mut sampler,
                (Type::Texture(t), Thing::View { .. }) if t.shape == TexShape::Buffer => &mut own,
                (Type::Texture(t), Thing::Texture(_)) if t.shape != TexShape::Buffer => &mut own,
                (Type::Sampler { .. }, Thing::Sampler(_)) => &mut own,
                (Type::AccelerationStructure, Thing::Scene(_)) => &mut own,
                (
                    Type::ConstantBuffer { .. }
                    | Type::ParameterBlock { .. }
                    | Type::StructuredBuffer { .. }
                    | Type::ByteBuffer { .. },
                    Thing::Buffer(_) | Thing::Elements { .. },
                ) => &mut own,
                _ => continue,
            };
            *place = handle;
        }
        // Without its sampler, the first use of the texture ends the run.
        Ok(own.map(|own| match sampler {
            Some(sampler) => own.with_sampler(sampler),
            None => own,
        }))
    }
    /// Lets a buffer count from the number in another one.
    fn count(
        &mut self,
        plan: &Plan,
        buffer: Handle,
        counter: Option<String>,
        name: &str,
    ) -> Result<(), Stop> {
        let Some(counter) = counter else {
            let what = format!("nothing is bound to the counter of '{name}'");
            return Err(Stop::Failed(what));
        };
        let Thing::Buffer(bytes) = plan.thing(&counter)? else {
            return Err(wrong(format!("'{counter}' cannot count")));
        };
        let start = bytes.first_chunk().map(|word| u32::from_le_bytes(*word));
        let start = start.ok_or_else(|| wrong(format!("'{counter}' has no room for a number")))?;
        let counter = self.handles[&counter];
        let others = self.counters.iter().find(|(of, _)| *of == buffer);
        if others.is_some_and(|(_, other)| *other != counter) {
            return Err(lacking("one buffer with two counters"));
        }
        if let Some(b) = self.host.buffer_mut(buffer) {
            b.counter = start;
        }
        self.counters.push((buffer, counter));
        Ok(())
    }
}

/// Everything in the plan, with the links between the buffers.
fn made(plan: &Plan) -> Result<Bound, Stop> {
    let mut host = Host::new();
    let mut handles = BTreeMap::new();
    for (name, thing) in &plan.things {
        let handle = match thing {
            Thing::Buffer(bytes) => host.add_buffer(bytes),
            Thing::Texture(image) => host.add_image(image.clone()),
            Thing::Sampler(sampler) => host.add_sampler(*sampler),
            Thing::Scene(scene) => host.add_scene(scene.clone()),
            Thing::View { .. } | Thing::Elements { .. } => continue,
        };
        handles.insert(name.clone(), handle);
    }
    for ((buffer, at), link) in &plan.links {
        let bits = match link {
            Link::Address { to, distance } => match plan.thing(to)? {
                Thing::Buffer(_) | Thing::Scene(_) => host.address(handles[to]) + distance,
                // What leads to these is followed by its place, so nobody reads the number.
                _ => 0,
            },
            Link::Number(number) => *number,
        };
        let place = usize::try_from(*at).ok().and_then(|at| {
            let buffer = host.buffer_mut(*handles.get(buffer)?)?;
            buffer.bytes.get_mut(at..at + 8)
        });
        let place = place.ok_or_else(|| wrong(format!("'{buffer}' has no place for a link")))?;
        place.copy_from_slice(&bits.to_le_bytes());
    }
    // These see the buffers as they are when the shader starts.
    for (name, thing) in &plan.things {
        let handle = match thing {
            Thing::View { buffer, format } => {
                let bytes = handles.get(buffer).and_then(|h| host.buffer(*h));
                let bytes = bytes.ok_or_else(|| wrong(format!("there is no '{buffer}'")))?;
                let image = texels(*format, &bytes.bytes);
                host.add_image(image.ok_or_else(|| wrong(format!("'{name}' has no texels")))?)
            }
            Thing::Elements { buffer, .. } => match handles.get(buffer) {
                Some(handle) => *handle,
                None => return Err(wrong(format!("there is no '{buffer}'"))),
            },
            Thing::Buffer(_) | Thing::Texture(_) | Thing::Sampler(_) | Thing::Scene(_) => continue,
        };
        handles.insert(name.clone(), handle);
    }
    Ok(Bound {
        host,
        handles,
        counters: Vec::new(),
    })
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

/// The resource in a parameter, and how many of them there are if the program says it.
fn one_of(m: &Module<Target>, mut ty: TypeId) -> (Type, Option<u32>) {
    let mut count = Some(1u32);
    loop {
        match m.ty(ty) {
            Type::Array { elem, len, .. } => {
                count = count.and_then(|n| n.checked_mul(len));
                ty = elem;
            }
            Type::LateArray { elem, .. } | Type::RuntimeArray { elem, .. } => {
                count = None;
                ty = elem;
            }
            one => return (one, count),
        }
    }
}

/// The bytes that the interpreter has for a resource in the memory of a parameter.
fn room(ty: Type) -> Result<usize, Stop> {
    match ty {
        Type::StructuredBuffer { .. } | Type::ByteBuffer { .. } => Ok(16),
        Type::ConstantBuffer { .. }
        | Type::ParameterBlock { .. }
        | Type::Texture(_)
        | Type::Sampler { .. }
        | Type::AccelerationStructure => Ok(8),
        _ => Err(lacking("a parameter of this type")),
    }
}

/// What the plan has at the bindings of a parameter, for each of its elements.
fn found(plan: &Plan, m: &Module<Target>, g: &Global) -> Result<Found, Stop> {
    if g.kind == GlobalKind::Heap && g.bindings.is_empty() {
        // Every type sees the same heap. What the plan has there for another type is no resource of this one.
        let all = plan.heap.iter().cloned();
        return Ok((0..).zip(all.map(|name| vec![name])).collect());
    }
    let is_step = |b: &&Binding| b.class == BindClass::MetalBuffer;
    let way: Vec<Binding> = g.bindings.iter().filter(is_step).copied().collect();
    if let [first, steps @ .., last] = &way[..] {
        return in_block(plan, m, g, *first, steps, *last);
    }
    let mut all: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for b in &g.bindings {
        let element = |slot: &Slot| match (b.class, *slot) {
            (BindClass::Descriptor, Slot::Descriptor(set, index, element)) => {
                (set == b.set && index == b.index).then_some(element)
            }
            (
                BindClass::ConstantRegister
                | BindClass::ResourceRegister
                | BindClass::UnorderedRegister
                | BindClass::SamplerRegister,
                Slot::Register(class, set, index),
            ) => (b.class.name().starts_with(class) && set == b.set)
                .then(|| index.checked_sub(b.index))
                .flatten(),
            (
                BindClass::MetalBuffer | BindClass::MetalTexture | BindClass::MetalSampler,
                Slot::Argument(class, index),
            ) => b
                .class
                .name()
                .starts_with(class)
                .then(|| index.checked_sub(b.index))
                .flatten(),
            _ => None,
        };
        match b.class {
            BindClass::Descriptor
            | BindClass::ConstantRegister
            | BindClass::ResourceRegister
            | BindClass::UnorderedRegister
            | BindClass::SamplerRegister
            | BindClass::MetalBuffer
            | BindClass::MetalTexture
            | BindClass::MetalSampler => {
                for (slot, names) in &plan.slots {
                    if let Some(k) = element(slot) {
                        all.entry(k).or_default().extend(names.iter().cloned());
                    }
                }
            }
            BindClass::PushConstant => all.entry(0).or_default().extend(plan.pushed.clone()),
            // It says something about the picture and comes beside the place of the resource.
            BindClass::InputAttachment => {}
            BindClass::ShaderRecord => return Err(lacking("the data of a shader record")),
        }
    }
    Ok(all.into_iter().collect())
}

/// Follows the pointers to an argument buffer of Metal, and takes what is at the last place.
fn in_block(
    plan: &Plan,
    m: &Module<Target>,
    g: &Global,
    first: Binding,
    steps: &[Binding],
    last: Binding,
) -> Result<Found, Stop> {
    let first = plan.slots.get(&Slot::Argument('b', first.index));
    let mut block = first.and_then(|names| names.first());
    let behind = |block: Option<&String>, at: u64| {
        let link = plan.links.get(&(block?.clone(), at));
        link.and_then(|link| match link {
            Link::Address { to, distance: 0 } => Some(to),
            _ => None,
        })
    };
    for step in steps {
        block = behind(block, step.index.into());
    }
    // The places of the elements, the outermost array first.
    let mut places = vec![u64::from(last.index)];
    let mut ty = g.ty;
    while let Type::Array { elem, len, stride } = m.ty(ty) {
        let each = |at: &u64| {
            let at = *at;
            (0..u64::from(len)).map(move |k| at + k * u64::from(stride))
        };
        places = places.iter().flat_map(each).collect();
        ty = elem;
    }
    let pair = g.bindings.iter().filter(|b| b.class != last.class).count();
    if pair > 0 {
        return Err(lacking("something with two kinds of places in a block"));
    }
    let names = places.iter().map(|&at| behind(block, at));
    let names = names.map(|name| name.into_iter().cloned().collect());
    Ok((0..).zip(names).collect())
}

/// The buffers whose hidden counter the functions change. Direct3D has instructions of its own for the elements that are counted.
fn counted(
    m: &Module<Target>,
    funcs: impl Iterator<Item = FuncId>,
) -> Result<BTreeSet<GlobalId>, Stop> {
    let mut all = BTreeSet::new();
    for f in funcs {
        let body = &m.funcs[f].body;
        let mut defs = BTreeMap::new();
        for &i in body.order.as_slice() {
            for v in body.insts[i].results.iter() {
                defs.insert(v, i);
            }
        }
        for &i in body.order.as_slice() {
            if !matches!(
                body.insts[i].op,
                Op::BufCount | Op::BufAppend | Op::BufConsume
            ) {
                continue;
            }
            let mut v = body.args(i)[0];
            all.insert(loop {
                if let Some(c) = v.as_const() {
                    match m.consts.get(c) {
                        Const::Global(g) => break *g,
                        _ => return Err(lacking("which buffer counts")),
                    }
                }
                let def = v.as_value().and_then(|v| defs.get(&v));
                match def {
                    Some(&i) if matches!(body.insts[i].op, Op::Load | Op::ElemPtr) => {
                        v = body.args(i)[0];
                    }
                    _ => return Err(lacking("which buffer counts")),
                }
            });
        }
    }
    Ok(all)
}

/// The buffer in which an element of a parameter counts.
fn counter(
    plan: &Plan,
    g: &Global,
    element: u32,
    things: &[String],
    lang: Lang,
) -> Result<Option<String>, Stop> {
    if lang.is_d3d() {
        for name in things {
            if let Thing::Elements { counter, .. } = plan.thing(name)? {
                return Ok(counter.clone());
            }
        }
        return Ok(None);
    }
    // Without a binding of its own, a counter has the number behind that of its buffer. The emitters say the same.
    let mut places = g
        .bindings
        .iter()
        .filter(|b| b.class == BindClass::Descriptor);
    let (first, second) = (places.next(), places.next());
    let place = match (first, second) {
        (_, Some(b)) => Slot::Descriptor(b.set, b.index, element),
        (Some(b), None) => Slot::Descriptor(b.set, b.index + 1, element),
        _ => return Err(lacking("where the counter of a buffer is")),
    };
    let names = plan.slots.get(&place);
    Ok(names.and_then(|names| names.first()).cloned())
}

fn places(bindings: &[Binding]) -> String {
    let one = |b: &Binding| format!("{} {} in {}", b.class.name(), b.index, b.set);
    match bindings {
        [] => "no place".to_string(),
        all => all.iter().map(one).collect::<Vec<_>>().join(" and "),
    }
}

fn about(name: &str, stop: Stop) -> Stop {
    let of = |what| format!("'{name}': {what}");
    match stop {
        Stop::Wrong(what) => Stop::Wrong(of(what)),
        Stop::Failed(what) => Stop::Failed(of(what)),
        Stop::Refused(what) => Stop::Refused(of(what)),
        Stop::Lacking(what) => Stop::Lacking(of(what)),
    }
}
