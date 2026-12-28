//! What no function can do with a texture, because of its shape or of what its texels hold.
//!
//! The library declares a function once for all textures, so a mistake shows only when the type is known.
//! Without this check, an emitter would write a call that the compiler of the target rejects.

use crate::facts::{Facts, Shape, Tables, split};
use core::ops::RangeInclusive;
use slag_base::{Diag, Diags, List, Range, Set, Span, Text, text};
use slag_ir::*;

/// How far a target can move the place at which it reads a texture.
fn reach(op: Op, lang: Lang) -> RangeInclusive<i32> {
    match op {
        // Direct3D takes the offset of four texels from a register, and uses six bits of it.
        Op::TexGather if lang.is_d3d() => -32..=31,
        _ => Sample::OFFSETS,
    }
}

/// Reports calls that the target cannot make, and leaves out offsets of nothing where there can be no offset.
///
/// The offsets have to be constants already if they can be.
pub fn check(m: &mut Module<Mono>, used: &[FuncId], platform: &Platform, diags: &mut Diags) {
    let (mut tables, funcs) = split(m);
    for &f in used {
        let mut far = Set::new();
        let b = &mut funcs[f].body;
        for k in 0..b.order.len() {
            let id = b.order.as_slice()[k];
            let i = b.insts[id];
            if !matches!(
                i.op,
                Op::TexSample | Op::TexGather | Op::TexLoad | Op::TexLod
            ) {
                continue;
            }
            let texture = b.args(id)[0];
            let ty = match texture.as_value() {
                Some(v) => b.values[v],
                None => Facts::<Mono>::const_ty(&mut tables, texture),
            };
            let Type::Texture(t) = tables.types.get(ty) else {
                continue;
            };
            let s = Sample::from_bits(i.data);
            if t.shape == TexShape::Cube && s.offset && i.op != Op::TexLod {
                let args = b.insts[id].args;
                let list = b.args.slice_mut(args);
                let last = list.len() - 1;
                let place = last - s.min_level as usize;
                if Facts::<Mono>::number(&tables, list[place]) == Some(0) {
                    list[place] = list[last];
                    b.insts[id].args = Range::new(args.start, args.end - 1);
                    b.insts[id].data = Sample { offset: false, ..s }.to_bits();
                    continue;
                }
            }
            let elem = tables.types.get(t.elem).scalar();
            if let Some((what, help)) = mistake(&t, elem, i.op, s, platform.lang) {
                let place = Span::at(i.loc, 1);
                // Metal has no type for such a depth texture at all.
                let is_absent = platform.lang == Lang::Metal
                    && matches!(t.shape, TexShape::D1 | TexShape::D3)
                    && s.compare;
                let code = if is_absent { 55204 } else { 41400 };
                diags.push(Diag::error(code, place, what).help(help));
                continue;
            }
            if platform.lang == Lang::Interp || i.op == Op::TexLod {
                continue;
            }
            let Some(offset) = offset_too_far(&mut tables, b, id, platform.lang) else {
                continue;
            };
            if i.op == Op::TexLoad {
                far.insert(id);
            } else {
                diags.push(too_far(offset, i, platform.lang));
            }
        }
        if !far.is_empty() {
            let edit = &mut Moved {
                t: &mut tables,
                far,
            };
            funcs[f].body = Copier::run(&funcs[f].body, edit);
        }
    }
}

/// The offsets of an instruction, which stand behind its other operands.
fn offsets(i: &Inst, args: &[Val]) -> core::ops::Range<usize> {
    let s = Sample::from_bits(i.data);
    let n = if s.offsets { 4 } else { s.offset as usize };
    let end = args.len() - s.min_level as usize;
    end - n..end
}

/// The first part of a constant offset that some device cannot have.
fn offset_too_far(t: &mut Tables<'_>, b: &Body<Mono>, id: InstId, lang: Lang) -> Option<i32> {
    let i = &b.insts[id];
    let args = b.args(id);
    let range = reach(i.op, lang);
    args[offsets(i, args)].iter().find_map(|&v| {
        let parts = numbers(t, v);
        parts.into_iter().flatten().find(|o| !range.contains(o))
    })
}

/// The parts of a constant number or vector.
fn numbers(t: &mut Tables<'_>, v: Val) -> List<Option<i32>> {
    if v.as_const::<ConstId>().is_none() {
        return List::new();
    }
    let ty = Facts::<Mono>::const_ty(t, v);
    let parts = match Facts::<Mono>::shape(t, ty) {
        Shape::Vector(_, n) => (0..n).map(|k| Facts::<Mono>::part(t, v, k)).collect(),
        _ => List::from([Some(v)]),
    };
    let number = |p: Option<Val>| Facts::<Mono>::number(t, p?).map(|n| n as u32 as i32);
    parts.into_iter().map(number).collect()
}

/// The place in a texture has fractions, and moving it by texels needs the size of the level that is read.
/// So nothing can stand for an offset that the device does not have.
fn too_far(offset: i32, i: Inst, lang: Lang) -> Diag {
    let range = reach(i.op, lang);
    let (place, is_error) = match lang {
        Lang::Spirv | Lang::Glsl => ("on every Vulkan device", false),
        // Its compiler has the last word, but says nothing from shader model 6.7 on.
        Lang::Hlsl => ("in Direct3D", false),
        Lang::Dxil => ("in Direct3D", true),
        Lang::Metal => ("in Metal", true),
        Lang::Wgsl | Lang::Interp => ("in WebGPU", true),
    };
    let what = text!(
        "only offsets from {} to {} work {place}, but this one is {offset}",
        range.start(),
        range.end()
    );
    let at = Span::at(i.loc, 1);
    let d = match is_error {
        true => Diag::error(55204, at, what),
        false => Diag::warning(55204, at, what),
    };
    d.help("add the offset to the coordinate, divided by the size of the texture")
}

/// Adds the offsets of loads to the places that they read.
struct Moved<'a, 'b> {
    t: &'a mut Tables<'b>,
    far: Set<InstId>,
}

impl Edit<Mono, Mono> for Moved<'_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        if !self.far.contains(&id) {
            return false;
        }
        let i = c.src.insts[id];
        let mut args = c.vals(c.src.args(id), self);
        let at = offsets(&i, &args).start;
        let offset = args.remove(at);
        // The number of a layer stands behind the coordinates, and it stays.
        let ty = Facts::<Mono>::ty_of(self.t, &c.out, args[1]);
        let given = numbers(self.t, offset);
        let steps = given.into_iter().map(|n| n.unwrap_or(0));
        let mut steps = steps.chain(core::iter::repeat(0));
        let by = match self.t.types.get(ty) {
            Type::Vector(s, n) => {
                let step = |o: i32| self.t.consts.add(Const::Scalar(s, o as u32 as u64));
                let parts = steps.by_ref().take(n as usize).map(step).collect();
                self.t.consts.add(Const::Composite(ty, parts))
            }
            t => {
                let s = t.scalar().unwrap_or(Scalar::I32);
                let o = steps.next().unwrap_or(0);
                self.t.consts.add(Const::Scalar(s, o as u32 as u64))
            }
        };
        args[1] = c.out.val(Op::Add, 0, &[args[1], Val::constant(by)], ty);
        let how = Sample {
            offset: false,
            ..Sample::from_bits(i.data)
        };
        let results: List<TypeId> = i.results.iter().map(|v| c.src.values[v]).collect();
        let new = c.out.emit(i.op, how.to_bits(), &args, &results);
        c.out.set_flags(new, i.flags);
        let made: List<Val> = c.out.results(new).iter().map(Val::value).collect();
        for (old, new) in i.results.iter().zip(made) {
            c.map(old, new);
        }
        true
    }
}

/// What is wrong with a call, and what to write instead.
fn mistake(
    t: &Texture,
    elem: Option<Scalar>,
    op: Op,
    s: Sample,
    lang: Lang,
) -> Option<(Text, &'static str)> {
    let flat = matches!(t.shape, TexShape::D2 | TexShape::Cube);
    if op == Op::TexGather && !flat {
        return Some((
            text!("only textures with two dimensions and cubes can give four texels at once"),
            "read the texels one by one with 'Load'",
        ));
    }
    if op == Op::TexGather && lang.is_d3d() && elem.is_some_and(|s| s.bits() == 64) {
        return Some((
            text!("Direct3D cannot gather texels with 64 bits"),
            "read the texels one by one with 'Load'",
        ));
    }
    if op == Op::TexLoad {
        // The images of Vulkan are written side by side, so their cubes can also be read like that.
        let can = match lang {
            Lang::Metal | Lang::Interp => !t.array,
            Lang::Spirv | Lang::Glsl => t.is_storage(),
            _ => false,
        };
        if t.shape == TexShape::Cube && !can {
            return Some((
                text!("{} cannot read a single texel of this cube", lang.title()),
                "use 'SampleLevel' with a sampler that takes the nearest texel",
            ));
        }
    }
    if t.shape == TexShape::Cube && s.offset && op != Op::TexLod {
        return Some((
            text!(
                "there is no offset within a cube, because the next texel can be on another side"
            ),
            "change the direction instead",
        ));
    }
    if t.shape == TexShape::D3 && s.compare && op != Op::TexLod {
        return Some((
            text!("the texels of a texture with three dimensions cannot be compared"),
            "read the texel and compare it with '<'",
        ));
    }
    if t.shape == TexShape::D1
        && s.compare
        && op != Op::TexLod
        && matches!(lang, Lang::Metal | Lang::Wgsl)
    {
        return Some((
            text!(
                "{} cannot compare the texels of a texture with one dimension",
                lang.title()
            ),
            "use a texture with two dimensions that is one texel high",
        ));
    }
    let filters = (lang.is_d3d() || lang == Lang::Wgsl) && matches!(op, Op::TexSample | Op::TexLod);
    let fractions = matches!(elem, Some(Scalar::F16 | Scalar::F32));
    (filters && !fractions).then(|| {
        (
            text!(
                "{} can only sample textures of 'float' or 'half'",
                lang.title()
            ),
            "read whole numbers with 'Load'",
        )
    })
}
