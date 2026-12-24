//! What an entry point has to ask for because its threads look at each other.
//!
//! The hardware compares the four threads of a quad. Fragment shaders have quads, and compute shaders have to say which threads form one.

use slag_base::{Diag, Diags, Loc, Span, Table};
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
}

/// Whether an instruction computes derivatives.
pub(crate) fn compares(i: &Inst) -> bool {
    match i.op {
        Op::Ddx | Op::Ddy | Op::Fwidth | Op::TexLod => true,
        Op::TexSample => matches!(
            Sample::from_bits(i.data).level,
            Level::Implicit | Level::Bias
        ),
        _ => false,
    }
}

fn looks(i: &Inst) -> Looks {
    let at_votes =
        i.op == Op::Wave && matches!(Wave::from_bits(i.data), Wave::QuadAny | Wave::QuadAll);
    Looks {
        at_slopes: compares(i),
        slope: i.loc,
        at_votes,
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
        }
        all[f] = sum;
    }
    for e in m.entries.ids() {
        let e = &mut m.entries[e];
        let looks = all[e.func];
        if looks.at_votes && platform.lang.is_khronos() {
            // Without them a derivative behind the condition is undefined, and that is what the condition is for.
            e.setup.quad_slopes = true;
            e.setup.reconverges = true;
        }
        let mut place = m.funcs[e.func].span;
        if platform.lang == Lang::Wgsl && looks.at_slopes && e.stage != Stage::Fragment {
            let what = "this samples a texture with a level that comes from derivatives, which WGSL has only in fragment shaders";
            let help = "use 'SampleLevel' or 'SampleGrad'";
            diags.push(Diag::error(36107, place, what).help(help));
            continue;
        }
        if e.stage != Stage::Compute {
            continue;
        }
        // What only the host knows counts as more than one, because a constant for one thread would be of no use.
        let natural = match e.threads[1] {
            Count::Known(1) => Fours::Rows,
            _ => Fours::Quads,
        };
        let [x, y, z] = e.threads.map(|t| match t {
            Count::Known(n) => Some(n),
            Count::Constant(g, _) => match m.globals[g].init.map(|c| m.consts.get(c)) {
                Some(Const::Scalar(_, n)) => Some(*n as u32),
                // It depends on other constants, so only the host knows whether it fits.
                Some(_) => None,
                None => Some(1),
            },
        });
        if platform.lang.is_d3d() {
            // Direct3D has no word for it and decides like this itself.
            if looks.at_slopes && e.setup.fours.is_some_and(|f| f != natural) {
                let what = "this order of the threads for derivatives in Direct3D";
                diags.push(Diag::unsupported(place, what));
                continue;
            }
        }
        // What HLSL says goes to a compiler that checks the numbers itself.
        if platform.lang == Lang::Hlsl {
            continue;
        }
        // Metal has no rule for the size of a group that samples textures.
        if looks.at_slopes && e.setup.fours.is_none() && platform.lang != Lang::Metal {
            e.setup.fours = Some(natural);
            // Nobody wrote that the group is divided, so this shows what needs it.
            if !looks.slope.is_none() {
                place = Span::at(looks.slope, 1);
            }
        }
        let threads = [x, y, z];
        if let Some(d) = e.setup.fours.and_then(|f| f.misfit(threads, place)) {
            diags.push(d);
        }
    }
}
