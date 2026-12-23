//! Errors as values: how `throw`, `try` and `catch` become ordinary control flow.
//!
//! A function that can throw returns a `Result`, and every `try` looks at it right after the call.
//! A handler is what follows a `block`, and an error leaves that `block` like `break` does.

use super::{Lower, Target};
use slag_ir::{Op, TermId, Val};
use slag_sema::{JumpId, LocalId, NodeId, NodeKind, Res, StepId};

/// The fields of `Result` in the library.
const FAILED: u32 = 0;
const VALUE: u32 = 1;
const ERROR: u32 = 2;

/// What happens to the errors of a call.
#[derive(Clone, Copy)]
pub(super) struct Tried {
    pub throws: TermId,
    pub to: Option<JumpId>,
}

impl Lower<'_> {
    pub(super) fn try_call(&mut self, call: NodeId, tried: Tried) -> Res<Val> {
        match self.t.nodes[call].kind {
            NodeKind::Call { func, args } => self.call(func, args, self.ty(call), Some(tried)),
            _ => Ok(Val::constant(TermId::ERROR)),
        }
    }
    /// Sends the error in the result of a call on its way, or gives the value of type `ty` in it.
    pub(super) fn unpack(&mut self, result: Val, ty: TermId, tried: Tried) -> Res<Val> {
        let failed = self.b.val(Op::Field, FAILED, &[result], TermId::BOOL);
        let i = self.b.begin(Op::If, 0, &[failed], 2, &[]);
        self.open(i, 0);
        let error = self.b.val(Op::Field, ERROR, &[result], tried.throws);
        self.throw(error, tried.to)?;
        self.close();
        self.open(i, 1);
        self.break_out(i);
        self.close();
        Ok(match ty {
            TermId::VOID => Val::constant(ty),
            _ => self.b.val(Op::Field, VALUE, &[result], ty),
        })
    }
    /// Sends an error to its handler, or out of the function when there is none.
    pub(super) fn throw(&mut self, error: Val, to: Option<JumpId>) -> Res<()> {
        let Some(&Target { inst, defers }) = to.and_then(|id| self.jumps.get(&id)) else {
            self.run_defers(0)?;
            if !self.b.ended() {
                self.return_result(true, None, error);
            }
            return Ok(());
        };
        self.run_defers(defers)?;
        if !self.b.ended() {
            // A handler for every type of error does not get to see it.
            let seen = self.b.results(inst).len();
            self.b.jump(Op::Break, inst, &[error][..seen]);
        }
        Ok(())
    }
    /// Ends a function that can throw, but did not.
    pub(super) fn return_value(&mut self, value: Option<Val>) {
        let error = self.zero(self.throws);
        self.return_result(false, value, error);
    }
    fn return_result(&mut self, failed: bool, value: Option<Val>, error: Val) {
        let value = match (value, self.result) {
            // The field that nobody reads holds nothing then.
            (_, TermId::VOID) => self.zero(TermId::NONE),
            (Some(v), _) => v,
            (None, ty) => self.zero(ty),
        };
        let failed = Val::constant(self.w.terms.bool(failed));
        let ty = self.w.returned(self.result, self.throws);
        let r = self.b.val(Op::Make, 0, &[failed, value, error], ty);
        self.b.emit(Op::Return, 0, &[r], &[]);
    }
    /// `do body catch (param) handler`
    pub(super) fn catch(
        &mut self,
        id: JumpId,
        param: Option<LocalId>,
        body: StepId,
        handler: StepId,
    ) -> Res<()> {
        let error = param.map(|l| self.t.locals[l].ty);
        let whole = self.b.begin(Op::Block, 0, &[], 1, &[]);
        self.open(whole, 0);
        let caught = self.b.begin(Op::Block, 0, &[], 1, error.as_slice());
        let target = Target {
            inst: caught,
            defers: self.defers.len(),
        };
        self.jumps.insert(id, target);
        self.open(caught, 0);
        self.step(body)?;
        self.break_out(whole);
        self.close();
        self.b.end_unless_left(caught);
        if let Some(l) = param {
            let v = self.b.result(caught, 0);
            self.b.name(v, self.t.locals[l].name);
            self.declare(l, Some(v));
        }
        self.step(handler)?;
        self.break_out(whole);
        self.close();
        self.b.end_unless_left(whole);
        Ok(())
    }
}
