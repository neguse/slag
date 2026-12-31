//! What an entry point has to ask for because its threads look at each other.
//!
//! The hardware compares the four threads of a quad. Fragment shaders have quads, and compute shaders have to say which threads form one.

use slag_base::{Diag, Diags, Loc, Table};
use slag_ir::*;

/// What a function does itself or through what it calls.
#[derive(Clone, Copy, Default)]
struct Looks {
    /// It computes derivatives.
    at_slopes: bool,
    /// The place of the first of them.
    slope: Loc,
    /// It asks whether a condition holds in the quad, usually to sample a texture behind it.
    at_votes: bool,
    /// It asks the other threads of the quad for anything.
    at_quads: bool,
}

fn looks(i: &Inst) -> Looks {
    let wave = (i.op == Op::Wave).then(|| Wave::from_bits(i.data));
    Looks {
        at_slopes: i.has_slopes(),
        slope: i.loc,
        at_votes: matches!(wave, Some(Wave::QuadAny | Wave::QuadAll)),
        at_quads: wave.is_some_and(Wave::is_of_quad),
    }
}

/// Completes what the attributes of the entry points say. `order` has callees first.
pub fn ask(m: &mut Module<Mono>, order: &[FuncId], platform: &Platform, diags: &mut Diags) {
    let mut all: Table<FuncId, Looks> = m.funcs.iter().map(|_| Looks::default()).collect();
    for &f in order {
        let b = &m.funcs[f].body;
        let mut sum = Looks::default();
        for &i in b.order.as_slice() {
            let i = &b.insts[i];
            let one = match i.op {
                op if op.names_function() => all[FuncId(i.data)],
                _ => looks(i),
            };
            if one.at_slopes && !sum.at_slopes {
                (sum.at_slopes, sum.slope) = (true, one.slope);
            }
            sum.at_votes |= one.at_votes;
            sum.at_quads |= one.at_quads;
        }
        all[f] = sum;
    }
    for e in m.entries.ids() {
        let e = &mut m.entries[e];
        let looks = all[e.func];
        // Only these stages have derivatives that a condition could protect.
        let has_slopes = matches!(e.stage, Stage::Fragment | Stage::Compute);
        if looks.at_votes && has_slopes && platform.lang.is_khronos() {
            // Without them a derivative behind the condition is undefined, and that is what the condition is for.
            e.setup.quad_slopes = true;
            e.setup.reconverges = true;
        }
        let mut place = m.funcs[e.func].span;
        // WGSL has no derivatives there, and that is reported already.
        let is_refused = platform.lang == Lang::Wgsl && looks.at_slopes;
        if e.stage != Stage::Compute || is_refused {
            continue;
        }
        let natural = Fours::natural(e.threads, platform.lang);
        let [x, y, z] = e.threads.map(|t| match t {
            Count::Known(n) => Some(n),
            Count::Constant(g, _) => match m.globals[g].init.map(|c| m.consts.get(c)) {
                Some(Const::Scalar(_, n)) => Some(*n as u32),
                // It depends on other constants, so only the host knows whether it fits.
                Some(_) => None,
                None => Some(1),
            },
        });
        let mut fours = e.setup.fours.named();
        // Only SPIR-V and GLSL have words for the fours, so elsewhere the program can only name those that it gets anyway.
        let refused = match (platform.lang, fours) {
            // Direct3D means the same fours for derivatives and for its functions about quads.
            (Lang::Hlsl | Lang::Dxil, Some(fours)) if looks.at_slopes || looks.at_quads => {
                (fours != natural).then(|| natural.imposed(place))
            }
            // Metal leaves it to the graphics card, which takes threads that follow each other in every shape of a group.
            (Lang::Metal, Some(Fours::Quads)) if looks.at_quads => {
                let what = "Metal divides a group into rows of four threads";
                let help = "write '[DerivativeGroupLinear]'";
                Some(Diag::error(55204, place, what).help(help))
            }
            (Lang::Wgsl, Some(_)) if looks.at_quads => {
                let what = "WGSL does not say how the threads of a group form quads";
                let help = "remove the attribute, if any four threads will do";
                Some(Diag::error(55204, place, what).help(help))
            }
            _ => None,
        };
        if let Some(d) = refused {
            diags.push(d);
            continue;
        }
        // Metal has no rule for the size of a group that samples textures.
        if looks.at_slopes && fours.is_none() && platform.lang != Lang::Metal {
            fours = Some(natural);
            // Nobody wrote that the group is divided, so this shows what needs it.
            place = looks.slope.or(place);
        }
        let misfit = fours.and_then(|f| f.misfit([x, y, z], place));
        // The emitter of HLSL only warns about the numbers, because the compiler that gets the text checks them itself.
        if let Some(d) = misfit.filter(|_| platform.lang != Lang::Hlsl) {
            diags.push(d);
        }
        // Without words for the fours, the driver never learns what the source says, and only a comparison makes it divide the group.
        // On Metal that is a read from a quad, because a texture has its largest level there.
        let is_compared = looks.at_quads || looks.at_slopes && platform.lang != Lang::Metal;
        let has_words = platform.lang.is_khronos() || platform.lang == Lang::Interp;
        e.setup.fours = match fours {
            Some(fours) if is_compared || has_words => Divided::Into(fours),
            // The first shader models let any threads form a quad. Fours that are named would make the emitter ask for a newer one.
            None if is_compared && platform.lang.is_d3d() => Divided::ByModel,
            _ => Divided::Unsaid,
        };
    }
}
