//! Where the analysis says that the integers of a function lie.

use crate::common::eval::{V, leaves};
use crate::common::random::Rng;
use crate::common::*;
use slag_base::Names;
use slag_ir::*;
use slag_passes::ranges::Range;
use slag_passes::*;
use std::collections::BTreeMap;

/// What the operands of each instruction can be.
fn all_ranges(m: &mut Module<Mono>) -> BTreeMap<(FuncId, InstId), Vec<Option<Range>>> {
    let mut out = BTreeMap::new();
    let (t, funcs) = split(m);
    for (f, func) in funcs.iter() {
        ranges::walk(&func.body, &t, &mut |r, id| {
            let args = func.body.args(id).iter();
            out.insert((f, id), args.map(|&v| r.of(v)).collect());
        });
    }
    out
}

/// Runs programs, and looks at each number on the way.
fn check_programs(
    count: u64,
    make: impl Fn(u64, &mut Names) -> Module<Mono>,
    arguments: impl Fn(&Module<Mono>, FuncId, &mut Rng) -> Vec<V>,
) {
    let first = std::env::var("SLAG_FIRST_PROGRAM").map_or(1, |s| s.parse().unwrap());
    let mut ran = 0;
    for seed in first..first + count {
        let mut names = Names::new();
        let mut m = make(seed, &mut names);
        let problems = verify(&m, &names);
        assert!(problems.is_empty(), "seed {seed}: {problems:#?}");
        let found = all_ranges(&mut m);
        let last = FuncId(m.funcs.len() as u32 - 1);
        let mut r = Rng::new(seed ^ 0x5555);
        for _ in 0..8 {
            let args = arguments(&m, last, &mut r);
            let look = |f: FuncId, id: InstId, vs: &[V]| {
                for (k, (v, r)) in vs.iter().zip(&found[&(f, id)]).enumerate() {
                    for part in leaves(v) {
                        let (Some(r), V::Num(s, bits)) = (r, part) else {
                            continue;
                        };
                        let n = match s.is_signed() {
                            true => bits as i64 as i128,
                            false => bits as i128,
                        };
                        assert!(
                            Range::new(n, n).is_in(*r),
                            "seed {seed}, arguments {args:?}: operand {k} of {id:?} is {n}, and not in {r:?}\n{}",
                            print(&m, &names)
                        );
                    }
                }
            };
            ran += eval::run_watched(&look, &m, &names, last, &args, 200_000).is_ok() as u64;
        }
    }
    println!("{ran} runs");
    assert!(ran > count, "too few programs have a result");
}

#[test]
fn the_numbers_of_random_programs_lie_in_their_ranges() {
    let n = programs();
    for (size, functions, share) in [(5, 1, 1), (12, 2, 2), (30, 3, 4)] {
        let o = random::Options {
            size,
            functions,
            ..random::Options::default()
        };
        check_programs(
            n / share,
            |seed, names| random::module(seed, o, names),
            random::arguments,
        );
    }
}

/// These come much more often to the end of a range.
#[test]
fn numbers_at_the_ends_of_conditions_and_types_lie_in_their_ranges() {
    check_programs(5 * programs(), edges::module, edges::arguments);
}
