//! The assertions in the source that only the whole program answers.

use slag_base::{Diags, List, Names};
use slag_expand::Assertion;
use slag_ir::{FuncId, Module, Mono, Room};
use slag_passes::assertions::{self, Outcome};

/// Reports the assertions that do not hold, and takes them out of the program.
pub(crate) fn judge(
    module: &mut Module<Mono>,
    asked: &[Assertion],
    room: &mut Room,
    names: &Names,
    messages: &mut Diags,
) {
    let funcs: List<FuncId> = asked.iter().map(|a| a.func).collect();
    let must_be_known: List<bool> = asked.iter().map(Assertion::must_be_known).collect();
    let outcomes = assertions::outcomes(module, &funcs, &must_be_known, room, names, messages);
    for (a, outcome) in asked.iter().zip(outcomes) {
        match outcome {
            Outcome::Holds => {}
            Outcome::Fails => messages.push(a.fails()),
            Outcome::Unknown => messages.push(a.is_unknown()),
        }
    }
    assertions::remove(module, &funcs);
}
