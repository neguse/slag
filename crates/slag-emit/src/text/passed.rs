//! Results that a construct only passes on to the one around it.
//!
//! In the IR, the `if` at the end of a branch gives its result to the jump that ends the branch.
//! Written like that, each level has a variable of its own and copies the one of the level inside.
//! The inner construct can fill the variable of the outer one directly, because nothing reads that before the outer one has ended.
//! The text gets shorter, and compilers that read it see all the values of the variable next to each other.

use super::Emitter;
use slag_base::{Text, text};
use slag_ir::*;

impl Emitter<'_> {
    /// Notes which values the jump at the end of a region passes on, before the region is written.
    pub fn find_passed(&mut self, r: RegionId) {
        let body = self.body();
        let Some(last) = body.terminator(r) else {
            return;
        };
        let jump = &body.insts[last];
        if jump.op != Op::Break {
            return;
        }
        let names = self.results_of(InstId(jump.data));
        for (name, v) in names.iter().zip(body.args(last)) {
            // A value with a second use may be read after the variable has changed again.
            if let Some(v) = v.as_value()
                && !name.is_empty()
                && self.frame.plan.uses[v] == 1
            {
                self.frame.passed.insert(v, name.clone());
            }
        }
    }

    /// Writes a jump out of an `if` that chooses between two constants with `?:` as two branches, and gives whether it did.
    ///
    /// It does so only if the other branch gives a constant, too. Then the variable never holds anything else.
    /// Metal's compiler follows each constant to where it decides something, such as an index, only when all of them are stored by branches.
    pub fn branch(&mut self, jump: InstId) -> bool {
        let body = self.body();
        let target = InstId(body.insts[jump].data);
        let (&[v], [name]) = (body.args(jump), &self.results_of(target)[..]) else {
            return false;
        };
        let Some([on, yes, no]) = self.constants_of_choice(v) else {
            return false;
        };
        let ends = body.insts[target].regions.iter();
        let is_known = ends
            .filter_map(|r| body.terminator(r))
            .all(|end| end == jump || matches!(body.args(end), [a] if a.as_value().is_none()));
        if body.insts[target].op != Op::If || name.is_empty() || !is_known {
            return false;
        }
        let on = self.val(on);
        self.put(text!("if({})", on.text));
        for (word, value) in [("", yes), ("else", no)] {
            if !word.is_empty() {
                self.put(word);
            }
            self.open();
            let value = self.val(value);
            self.put(text!("{name} = {};", value.text));
            self.close();
        }
        true
    }
    /// The condition and the constants, if a value is a number that is chosen between two of them and has no name of its own.
    fn constants_of_choice(&self, v: Val) -> Option<[Val; 3]> {
        let body = self.body();
        let v = v.as_value().filter(|v| self.frame.plan.inline[*v])?;
        let i = self.frame.plan.defs[v].filter(|i| body.insts[*i].op == Op::Select)?;
        let &[on, yes, no] = body.args(i) else {
            return None;
        };
        let is_number = matches!(self.m.ty(body.values[v]), Type::Scalar(_));
        let is_fixed = yes.as_value().is_none() && no.as_value().is_none();
        (is_number && is_fixed).then_some([on, yes, no])
    }

    /// The variable for a result of a construct with regions.
    pub fn result_variable(&mut self, v: ValueId) -> Text {
        let Some(name) = self.frame.passed.get(&v).cloned() else {
            return self.declare_result_of(v);
        };
        self.stand_for(v, &name);
        name
    }
}
