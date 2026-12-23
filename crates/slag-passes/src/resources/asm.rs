//! Resources that a `spirv_asm` block takes or gives.

use super::*;
use crate::asm::{WIDTH, code_of};

impl Rewrite<'_, '_, '_> {
    /// Copies a block, with the resources among its arguments replaced by the globals that hold them.
    pub(super) fn asm(&mut self, c: C, id: InstId) {
        let src = c.src;
        let i = src.insts[id];
        let code = code_of(self.s.names, i.data);
        let mut args = List::new();
        let mut is_unused = false;
        for (n, &a) in src.args(id).iter().enumerate() {
            // The value says only which type is meant.
            if code.takes_type(n as u32) {
                args.push(a);
                continue;
            }
            let ty = whole_type(self.t, src, a);
            let v = match self.part(c, a) {
                Part::Data(v) | Part::Made(v) => Some(v),
                Part::Address(v) => Some(c.out.val(Op::AccelAt, 0, &[v], ty)),
                Part::Place(g, s) => match self.t.types.get(ty) {
                    Type::Ptr { to, .. } if !holds(self.t, to) => Some(self.address(c, g, &s, to)),
                    Type::Ptr { .. } => self.no_operand(i.loc, "the address of a resource"),
                    t if t.is_resource() => self.handle(c, g, &s),
                    _ => self.no_operand(i.loc, "a struct or an array with resources"),
                },
                Part::Parts(_) => self.no_operand(i.loc, "a resource that is put together"),
                Part::Nothing if self.of_static(a) || Self::has_several(&self.origin(a)) => {
                    self.report(i.loc);
                    None
                }
                Part::Nothing if code.assumes_valid && code.takes_value(n as u32) => {
                    is_unused = true;
                    None
                }
                Part::Nothing => {
                    self.report_unset(i.loc, WIDTH);
                    None
                }
            };
            args.push(v.unwrap_or_else(|| self.uint(0)));
        }
        let results: List<TypeId> = i.results.iter().map(|v| self.ty(src.values[v])).collect();
        if is_unused && !self.failed {
            // The author has promised that such a block has no effect besides its value.
            for (v, &ty) in i.results.iter().zip(&results) {
                let new = Facts::<Mono>::undef(self.t, ty);
                self.give_made(c, v, new);
            }
            return;
        }
        let new = c.out.emit(Op::Asm, i.data, &args, &results);
        for (o, n) in i.results.iter().zip(c.out.results(new).iter()) {
            self.give_made(c, o, Val::value(n));
        }
    }
    fn give_made(&mut self, c: C, old: ValueId, new: Val) {
        let part = match self.origins[old] {
            Origin::Data => Part::Data(new),
            _ => Part::Made(new),
        };
        self.set(c, old, part);
    }
    fn no_operand(&mut self, loc: Loc, what: &str) -> Option<Val> {
        if !self.failed {
            let at = Span::at(loc, WIDTH);
            let what = text!("{what} as an operand in 'spirv_asm'");
            self.s.diags.push(Diag::unsupported(at, what));
        }
        self.failed = true;
        None
    }
}

/// The same origin for a parameter that gets the value.
pub(super) fn passed(o: Origin) -> Origin {
    match o {
        Origin::Made(_) => Origin::Made(ValueId(0)),
        Origin::Parts(p) => Origin::Parts(p.into_iter().map(passed).collect()),
        o => o,
    }
}

/// What a parameter with this origin holds inside of the function.
pub(super) fn received(o: Origin, v: ValueId) -> Origin {
    match o {
        Origin::Made(_) => Origin::Made(v),
        Origin::Parts(p) => Origin::Parts(p.into_iter().map(|o| received(o, v)).collect()),
        o => o,
    }
}

/// Whether something of the value comes from a block. No construct can choose between such values.
pub(super) fn is_made(o: &Origin) -> bool {
    match o {
        Origin::Made(_) => true,
        Origin::Parts(p) => p.iter().any(is_made),
        _ => false,
    }
}
