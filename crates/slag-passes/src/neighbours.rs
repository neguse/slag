//! What an entry point has to ask for because its threads look at each other.
//!
//! The hardware compares the four threads of a quad. Fragment shaders have quads, and compute shaders have to say which threads form one.

use slag_base::{Diag, Diags, Table};
use slag_ir::*;

/// What a function does itself or through what it calls.
#[derive(Clone, Copy, Default)]
struct Looks {
    /// It computes derivatives.
    at_slopes: bool,
    /// It asks whether a condition holds in the quad, usually to sample a texture behind it.
    at_votes: bool,
}

fn looks(i: &Inst) -> Looks {
    let at_slopes = match i.op {
        Op::Ddx | Op::Ddy | Op::Fwidth | Op::TexLod => true,
        Op::TexSample => matches!(
            Sample::from_bits(i.data).level,
            Level::Implicit | Level::Bias
        ),
        _ => false,
    };
    let at_votes =
        i.op == Op::Wave && matches!(Wave::from_bits(i.data), Wave::QuadAny | Wave::QuadAll);
    Looks {
        at_slopes,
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
                Op::Call => all[FuncId(i.data)],
                _ => looks(i),
            };
            sum.at_slopes |= one.at_slopes;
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
        let place = m.funcs[e.func].span;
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
        }
        let is_odd = |n: Option<u32>| n.is_some_and(|n| n % 2 != 0);
        let count = [x, y, z]
            .into_iter()
            .try_fold(1u32, |all, n| n.map(|n| all.wrapping_mul(n)));
        let d = match e.setup.fours {
            Some(Fours::Quads) if is_odd(x) || is_odd(y) => Diag::error(
                31210,
                place,
                "a group of these threads cannot be divided into quads, which derivatives need",
            )
            .help("make the first two numbers of 'numthreads' multiples of 2"),
            Some(Fours::Rows) if count.is_some_and(|n| n % 4 != 0) => Diag::error(
                31211,
                place,
                "a group of these threads cannot be divided into fours, which derivatives need",
            )
            .help("make the number of threads in a group a multiple of 4"),
            _ => continue,
        };
        diags.push(d);
    }
}
