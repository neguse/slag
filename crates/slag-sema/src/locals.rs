//! Names that were declared in a block that has ended.

use crate::check::Fx;
use slag_base::{Name, Span};

impl Fx<'_> {
    /// Where a name was declared in a block of this body that has ended before `used`.
    pub(crate) fn ended(&self, name: Name, used: Span) -> Option<Span> {
        let variables = self.t.locals.iter().map(|(_, l)| (l.name, l.span));
        let others = self.w.children_of(self.scope).iter();
        let others = others.filter(|&s| self.w.blocks_inside.contains_key(s));
        let others = others.map(|&s| (self.w.syms[s].name, self.w.syms[s].span));
        // The last one is most likely the one that was meant.
        let is_before = |at: Span| at.start < used.start && at.start.0 > 0;
        let all = variables.chain(others);
        let found = all.filter(|&(n, at)| n == name && is_before(at));
        found.map(|f| f.1).max_by_key(|at| at.start)
    }
}
