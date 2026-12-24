//! What no function can do with a texture, because of its shape or of what its texels hold.
//!
//! The library declares a function once for all textures, so a mistake shows only when the type is known.
//! Without this check, an emitter would write a call that the compiler of the target rejects.

use crate::facts::{Facts, split};
use slag_base::{Diag, Diags, Range, Span, text};
use slag_ir::*;

/// Reports calls that the target cannot make, and leaves out offsets of nothing where there can be no offset.
///
/// The offsets have to be constants already if they can be.
pub fn check(m: &mut Module<Mono>, used: &[FuncId], platform: &Platform, diags: &mut Diags) {
    let (mut tables, funcs) = split(m);
    for &f in used {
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
            }
        }
    }
}

/// What is wrong with a call, and what to write instead.
fn mistake(
    t: &Texture,
    elem: Option<Scalar>,
    op: Op,
    s: Sample,
    lang: Lang,
) -> Option<(slag_base::Text, &'static str)> {
    let flat = matches!(t.shape, TexShape::D2 | TexShape::Cube);
    if op == Op::TexGather && !flat {
        return Some((
            text!("only textures with two dimensions and cubes can give four texels at once"),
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
                text!("{} cannot read a single texel of this cube", lang.name()),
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
                lang.name()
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
                lang.name()
            ),
            "read whole numbers with 'Load'",
        )
    })
}
