//! Places inside of values whose type is only known at run time.
//!
//! Such a value is kept as its bits, and where a part of it lies among them differs from type to type.
//! So a part has no address. The steps that lead to it wait here for the instruction that reads or writes it, and are done together with that one for each type.

use crate::dynamic::{Input, Numbers, Step};
use crate::func::{Copying, Replace};
use slag_base::{List, Map};
use slag_ir::{InstId, Op, Operand, TermId, Val, ValueId};

/// The steps that have not been done yet, for the values that stand for their results.
pub(crate) type Places = Map<ValueId, Waiting>;

pub(crate) struct Waiting {
    id: InstId,
    state: State,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    /// The steps only compute an address, so every use can do them again.
    Free,
    /// A method that gives a reference is among the steps. The next instruction has to use the result, because calling the method later could give something else.
    Next,
    /// The method has been called for the one use.
    Used,
}

/// What has been collected for one choice.
#[derive(Default)]
pub(crate) struct Steps {
    pub list: List<Step>,
    /// The values that the steps take from outside.
    pub vals: List<Val>,
}

impl Replace<'_> {
    /// Handles an instruction on a part of a value whose type is not known. `false` when it is something else.
    pub(crate) fn on_place(&mut self, c: &mut Copying<'_>, id: InstId) -> bool {
        if self.places.is_empty() {
            return false;
        }
        let states: List<State> = self.states(c, id).collect();
        let is_late =
            self.places.values().any(|w| w.state == State::Next) && !states.contains(&State::Next);
        if is_late {
            self.no_place(c, None);
            self.use_up();
        }
        if states.is_empty() {
            return false;
        }
        match c.src.insts[id].op {
            _ if states.contains(&State::Used) => self.no_place(c, Some(id)),
            Op::FieldPtr | Op::ElemPtr => self.wait(c, id),
            Op::Load | Op::Store | Op::Call => {
                self.choose(c, id);
                self.use_up();
            }
            _ => self.no_place(c, Some(id)),
        }
        true
    }
    fn states(&self, c: &Copying<'_>, id: InstId) -> impl Iterator<Item = State> {
        let args = c.src.args(id).iter().filter_map(|a| a.as_value());
        args.filter_map(|v| self.places.get(&v).map(|w| w.state))
    }
    fn use_up(&mut self) {
        for w in self.places.values_mut() {
            if w.state == State::Next {
                w.state = State::Used;
            }
        }
    }
    /// Leaves a step to the instruction that uses its result.
    pub(crate) fn wait(&mut self, c: &mut Copying<'_>, id: InstId) {
        let i = c.src.insts[id];
        let after_call = self.states(c, id).any(|s| s == State::Next);
        let state = match i.op == Op::Call || after_call {
            true => {
                self.use_up();
                State::Next
            }
            false => State::Free,
        };
        self.give_nothing(c, id);
        if let Some(result) = i.results.first() {
            self.places.insert(result, Waiting { id, state });
        }
    }
    pub(crate) fn no_place(&mut self, c: &mut Copying<'_>, id: Option<InstId>) {
        self.x.unsupported(
            self.w,
            "the address of a part of a value whose type is only known at run time",
            "copy the value to a variable of its type, change that, and store it again",
        );
        if let Some(id) = id {
            self.give_nothing(c, id);
        }
    }
    /// The operands of an instruction for a choice, after the steps that lead to them.
    pub(crate) fn inputs(
        &mut self,
        c: &mut Copying<'_>,
        args: &[Val],
        steps: &mut Steps,
        numbers: &mut Numbers,
    ) -> Option<List<Input>> {
        let mut inputs = List::new();
        for &a in args {
            let v = match a.operand::<TermId>() {
                Operand::Const(t) => {
                    inputs.push(Input::Const(self.numbered(numbers, t)?));
                    continue;
                }
                Operand::Value(v) => v,
            };
            if let Some(w) = self.places.get(&v) {
                let i = c.src.insts[w.id];
                let own = List::from(c.src.args(w.id));
                let args = self.inputs(c, &own, steps, numbers)?;
                let step = Step {
                    op: i.op,
                    data: match i.op {
                        Op::Call => self.numbered(numbers, TermId(i.data))?.0,
                        _ => i.data,
                    },
                    inputs: args,
                    result: Some(self.numbered(numbers, c.src.values[v])?),
                };
                steps.list.push(step);
                inputs.push(Input::Step(steps.list.len() as u32 - 1));
                continue;
            }
            let new = c.val(a, self);
            steps.vals.push(new);
            let ty = self.val_type(c, new);
            inputs.push(Input::Value(self.numbered(numbers, c.src.values[v])?, ty));
        }
        Some(inputs)
    }
}
