//! From which version on the language of a target has something.
//!
//! A host says which versions its devices take, so what only a later one has is a mistake of the program.
//! The functions of the core library say themselves what they need.
//! This is about everything else: stages, values of the hardware, types, and what instructions do.

use crate::values::place_of;
use slag_base::{Diags, Names, Set, Span};
use slag_ir::*;

/// What every version has.
pub const ALWAYS: (u8, u8) = (0, 0);

pub fn of_stage(lang: Lang, stage: Stage) -> (u8, u8) {
    match (lang, stage) {
        (Lang::Metal, Stage::Mesh | Stage::Amplification) => (3, 0),
        (Lang::Hlsl | Lang::Dxil, Stage::Mesh | Stage::Amplification) => (6, 5),
        (Lang::Hlsl | Lang::Dxil, Stage::Node) => (6, 8),
        (Lang::Hlsl | Lang::Dxil, s) if s.is_of_rays() => (6, 3),
        (Lang::Glsl, s) if s.is_of_rays() => (4, 60),
        _ => ALWAYS,
    }
}

pub fn of_system(lang: Lang, s: System) -> (u8, u8) {
    match (lang, s) {
        (Lang::Hlsl | Lang::Dxil, s) => match s {
            System::ViewId | System::Barycentrics => (6, 1),
            System::ShadingRate => (6, 4),
            System::CullPrimitive => (6, 5),
            System::StartVertex | System::StartInstance => (6, 8),
            _ => ALWAYS,
        },
        _ => ALWAYS,
    }
}

/// The first version in which the threads of a stage run beside each other in squares, so that they can compare numbers.
///
/// Those of a fragment shader always do.
pub fn of_neighbours(lang: Lang, stage: Stage) -> Option<(u8, u8)> {
    (lang.is_d3d() && stage != Stage::Fragment).then_some((6, 6))
}

/// What a value of a type is that not every version has, whatever the shader does with it.
fn of_type(m: &Module<Target>, lang: Lang, t: Type) -> Option<((u8, u8), &'static str)> {
    let query = "a ray query";
    Some(match (lang, t) {
        (Lang::Hlsl | Lang::Dxil, Type::RayQuery { flags }) if flags & rays::MICROMAPS != 0 => {
            ((6, 9), "a ray query with opacity micromaps")
        }
        (Lang::Hlsl | Lang::Dxil, Type::RayQuery { .. }) => ((6, 5), query),
        (Lang::Hlsl | Lang::Dxil, Type::HitObject) => ((6, 9), "a hit object"),
        (Lang::Metal, Type::RayQuery { .. }) => ((2, 4), query),
        (Lang::Metal, Type::Texture(t)) if m.ty(t.elem).scalar() == Some(Scalar::U64) => {
            ((3, 1), "a texture of 'uint64_t'")
        }
        (Lang::Glsl, Type::RayQuery { .. } | Type::AccelerationStructure) => {
            ((4, 60), "ray tracing")
        }
        // The register names all of them, and before this version it named one.
        (Lang::Hlsl, Type::RuntimeArray { elem, .. }) if m.ty(elem).is_resource() => {
            ((5, 1), "an array of resources without a length")
        }
        (Lang::Hlsl, Type::Array { elem, .. })
            if matches!(
                m.ty(elem),
                Type::ConstantBuffer { .. } | Type::ParameterBlock { .. }
            ) =>
        {
            ((5, 1), "an array of constant buffers")
        }
        (Lang::Hlsl | Lang::Dxil, Type::Texture(t)) if t.multisample && t.is_storage() => {
            ((6, 7), "a multisampled texture that shaders write to")
        }
        _ => return None,
    })
}

/// What an instruction does that not every version has, wherever it stands.
fn of_instruction(
    m: &Module<Target>,
    b: &Body<Target>,
    i: InstId,
    lang: Lang,
) -> Option<((u8, u8), &'static str)> {
    let (inst, args) = (&b.insts[i], b.args(i));
    let ty = |k: usize| match args.get(k)?.operand::<ConstId>() {
        Operand::Value(v) => Some(m.ty(b.values[v])),
        Operand::Const(c) => match *m.consts.get(c) {
            Const::Scalar(s, _) => Some(Type::Scalar(s)),
            Const::Composite(t, _) | Const::Zero(t) | Const::Undef(t) => Some(m.ty(t)),
            _ => None,
        },
    };
    let from_heap = args.iter().filter_map(|a| a.as_const()).any(
        |c| matches!(*m.consts.get(c), Const::Global(g) if m.globals[g].kind == GlobalKind::Heap),
    );
    if lang == Lang::Metal {
        return Some(match inst.op {
            Op::IsHelper => ((2, 3), "the question whether a pixel is a helper"),
            Op::Printf => ((3, 2), "'printf'"),
            _ => return None,
        });
    }
    if !lang.is_d3d() {
        return None;
    }
    if from_heap {
        return Some(((6, 6), "a resource that a number names"));
    }
    let is_small = |ty: Type| ty.scalar().is_some_and(|s| s.bits() == 16);
    let is_long = |ty: Type| ty.scalar().is_some_and(|s| s.bits() == 64);
    let result = |k| inst.results.iter().nth(k).map(|v| m.ty(b.values[v]));
    Some(match inst.op {
        Op::TexFeedback => ((6, 5), "sampler feedback"),
        // Before that, `half` is only another name for a number with 32 bits.
        Op::BitCast
            if lang == Lang::Hlsl
                && (ty(0).is_some_and(is_small) || result(0).is_some_and(is_small)) =>
        {
            ((6, 2), "the bits of a number with 16 bits")
        }
        Op::RayGet if inst.data == RayValue::GeometryIndex as u32 => (
            (6, 5),
            "the index of a geometry in a shader that a ray runs",
        ),
        Op::Wave => match Wave::from_bits(inst.data) {
            Wave::Match => ((6, 5), "comparing the threads of a wave"),
            w if w.takes_sets() && args.len() == 2 => {
                ((6, 5), "an operation over some of the threads of a wave")
            }
            // System values ask for them too, and those have no capability that says it.
            Wave::LaneCount | Wave::LaneIndex if lang == Lang::Hlsl => {
                ((6, 0), "a question about the threads of a wave")
            }
            _ => return None,
        },
        // The functions for other types than words are templates, which are younger.
        Op::ByteLoad if lang == Lang::Hlsl && result(0).is_some_and(is_long) => {
            ((6, 0), "a number with 64 bits in a 'ByteAddressBuffer'")
        }
        Op::ByteStore if lang == Lang::Hlsl && ty(2).is_some_and(is_long) => {
            ((6, 0), "a number with 64 bits in a 'ByteAddressBuffer'")
        }
        // The older ones take only integers, but for an exchange in a typed resource or in shared memory.
        Op::Atomic | Op::TexAtomic
            if lang == Lang::Hlsl
                && result(0).is_some_and(|t| t.scalar().is_some_and(Scalar::is_float)) =>
        {
            let is_raw = b.insts.iter().any(|(_, d)| {
                d.op == Op::BytePtr && d.results.iter().any(|v| Val::value(v) == args[0])
            });
            match Atomic::from_bits(inst.data) {
                Atomic::Load | Atomic::CompareExchange => {}
                Atomic::Exchange | Atomic::Store if is_raw => {}
                _ => return None,
            }
            ((6, 0), "this atomic operation on a 'float'")
        }
        Op::ReorderThread => ((6, 9), "putting threads into another order"),
        Op::Attribute if inst.data == Attribute::Vertex as u32 => {
            ((6, 1), "the value of an input at a vertex")
        }
        Op::TexLod if matches!(ty(1), Some(Type::Sampler { compare: true })) => {
            ((6, 8), "the level of a texture for a sampler that compares")
        }
        Op::TexSample => {
            let s = Sample::from_bits(inst.data);
            let offset = args.len() - 1 - s.min_level as usize;
            match s.level {
                Level::Bias | Level::Gradient if s.compare => {
                    ((6, 8), "comparing with a bias or a gradient")
                }
                Level::Explicit if s.compare => ((6, 7), "comparing with a level other than zero"),
                _ if s.offset && args[offset].as_value().is_some() => {
                    ((6, 7), "an offset that is not a constant")
                }
                _ => return None,
            }
        }
        _ => return None,
    })
}

/// Only the program knows what the text needs that it brings with it.
const OWN: &str = "code that the program has written itself";

/// The version that `__glsl_version(460)` asks for.
fn own_version(text: &str) -> (u8, u8) {
    let whole: u32 = text.parse().unwrap_or(0);
    let part = |n: u32| u8::try_from(n).unwrap_or(u8::MAX);
    (part(whole / 100), part(whole % 100))
}

/// Reports what the program needs from a later version than the host allows. The module contains only what is used.
///
/// SPIR-V is not here, because its grammar says for each instruction what it needs.
pub fn check(m: &Module<Target>, platform: &Platform, names: &Names, diags: &mut Diags) {
    // One other version is the cure for all uses, so the first one stands for them.
    let mut told: Set<&str> = Set::new();
    let mut report = |since, what: &'static str, at| {
        if !platform.allows(since) && told.insert(what) {
            diags.push(platform.too_old(since, what, at));
        }
    };
    for (_, f) in m.funcs.iter() {
        if platform.lang.is_d3d() && f.inline.is_exported() {
            report((6, 3), "a function that other code calls", f.span);
        }
        let b = &f.body;
        for &i in b.order.as_slice() {
            let at = Span::at(b.insts[i].loc, 1);
            if let Some((since, what)) = of_instruction(m, b, i, platform.lang) {
                report(since, what, at);
            }
            let text = b.args(i).first().and_then(|a| a.as_const());
            if b.insts[i].op == Op::Header
                && Header::from_bits(b.insts[i].data) == Header::GlslVersion
                && platform.lang == Lang::Glsl
                && let Some(&Const::String(text)) = text.map(|c| m.consts.get(c))
            {
                report(own_version(names.get(text)), OWN, at);
            }
        }
    }
    // A type that the program finds in its own text can bring such a line with it.
    for (_, s) in m.structs.iter().filter(|_| platform.lang == Lang::Glsl) {
        let outside = s.outside.iter().flat_map(|o| o.headers.iter());
        for &(_, text) in outside.filter(|h| h.0 == Header::GlslVersion) {
            report(own_version(names.get(text)), OWN, s.span);
        }
    }
    for (id, t) in m.types.iter() {
        if let Some((since, what)) = of_type(m, platform.lang, t) {
            report(since, what, place_of(m, &|t| t == id));
        }
    }
    if platform.lang == Lang::Metal {
        // Before that, the type of a matrix has no constructor for this memory, so nothing with one can be declared there.
        let is_matrix = |t: Type| matches!(t, Type::Matrix { .. });
        for (_, g) in m.globals.iter().filter(|(_, g)| g.space == Space::Shared) {
            if contains(&m.types, &m.structs, g.ty, is_matrix) {
                report((3, 0), "a matrix in 'groupshared' memory", g.span);
            }
        }
    }
    if !platform.lang.is_d3d() {
        return;
    }
    for (_, e) in m.entries.iter() {
        let at = m.funcs[e.func].span;
        match e.setup.lanes {
            Lanes::Any => {}
            Lanes::Exactly(_) => report((6, 6), "a number of lanes for each wave", at),
            Lanes::Within(..) => report((6, 8), "a range for the number of lanes", at),
        }
    }
    let is_long = |t: TypeId| matches!(m.ty(t).scalar(), Some(Scalar::I64 | Scalar::U64));
    if platform.lang == Lang::Hlsl && m.types.iter().any(|(t, _)| is_long(t)) {
        report((6, 0), "an integer with 64 bits", place_of(m, &is_long));
    }
    // Before that, HLSL calculates with 32 bits when a program says `half`, which harms only what lies in memory.
    let is_small = |s: Scalar| s.bits() == 16 && (s.is_int() || platform.lang == Lang::Dxil);
    let is_small = |t: TypeId| m.types.get(t).scalar().is_some_and(is_small);
    if m.types.iter().any(|(t, _)| is_small(t)) {
        let at = place_of(m, &is_small);
        report((6, 2), "a type with 16 bits", at);
    } else if let Some(at) = borders::halves_of_host(m) {
        report(
            (6, 2),
            "a number with 16 bits in memory that the host sees",
            at,
        );
    }
}
