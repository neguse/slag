//! Resources that code of a target takes or gives.

use super::*;
use crate::asm::Foreign;

impl Rewrite<'_, '_, '_> {
    /// Copies such an instruction, with the resources among its arguments replaced by the globals that hold them.
    pub(super) fn foreign(&mut self, c: C, id: InstId, code: &Foreign) {
        let src = c.src;
        let i = src.insts[id];
        let mut args = List::new();
        let mut is_unused = false;
        for (n, &a) in src.args(id).iter().enumerate() {
            // The value says only which type is meant.
            if code.takes_type(n as u32) {
                args.push(a);
                continue;
            }
            let ty = whole_type(self.t, src, a);
            if code.ignores(n as u32) {
                // It still counts, because the text has numbers for the others.
                let void = self.t.types.add(Type::Void);
                args.push(Facts::<Mono>::undef(self.t, void));
                continue;
            }
            let lang = self.s.platform.lang;
            let v = match self.part(c, a) {
                Part::Data(v) | Part::Made(v) => Some(v),
                Part::Address(v) => Some(c.out.val(Op::ResourceAt, 0, &[v], ty)),
                Part::Place(g, s) => match self.t.types.get(ty) {
                    Type::Ptr { to, .. } if !holds(self.t, to) => Some(self.address(c, g, &s, to)),
                    // Nobody may change what the module holds, and HLSL has no addresses that could tell the difference.
                    Type::Ptr { to, .. } if lang == Lang::Hlsl && self.is_plain(to) => {
                        self.handle(c, g, &s)
                    }
                    Type::Ptr { .. } => {
                        self.report(i.loc);
                        None
                    }
                    _ if self.is_plain(ty) => self.handle(c, g, &s),
                    _ => self.no_operand(code, i.loc, "a struct or an array with resources"),
                },
                Part::Parts(_) => self.no_operand(code, i.loc, "a resource that is put together"),
                // Only code that gives a resource itself comes here, and that cannot be the result of a branch.
                Part::Choice(..) => {
                    self.report(i.loc);
                    None
                }
                Part::Nothing if self.of_static(a) || Self::has_several(&self.origin(a)) => {
                    self.report(i.loc);
                    None
                }
                Part::Nothing if code.may_go(n as u32) => {
                    is_unused = true;
                    None
                }
                Part::Nothing => {
                    self.report_unset(i.loc, code.width());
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
        let new = c.out.emit(i.op, i.data, &args, &results);
        for (o, n) in i.results.iter().zip(c.out.results(new).iter()) {
            self.give_made(c, o, Val::value(n));
        }
    }
    /// Whether a value is a resource, or an array of resources, for which every target has a name.
    fn is_plain(&self, ty: TypeId) -> bool {
        match self.t.types.get(ty) {
            Type::Array { elem, .. }
            | Type::LateArray { elem, .. }
            | Type::RuntimeArray { elem, .. } => self.t.types.get(elem).is_resource(),
            t => t.is_resource(),
        }
    }
    /// Reports a variable that holds a resource. `true` when that is about code of the target, which could have taken it in HLSL.
    pub(super) fn variable_for_text(&mut self, src: &Body<Mono>, id: InstId) -> bool {
        let var = Val::value(src.insts[id].results.at(0));
        let takes_it = |(k, i): (InstId, &Inst)| i.op.is_native() && src.args(k).contains(&var);
        if self.s.platform.lang != Lang::Hlsl || !src.insts.iter().any(takes_it) {
            return false;
        }
        if !self.failed {
            let what = "a variable that holds a resource as an argument of code of the target";
            let at = Span::at(src.insts[id].loc, 1);
            self.s
                .diags
                .push(Diag::unsupported(at, what, "pass the resource itself"));
        }
        self.failed = true;
        true
    }
    fn give_made(&mut self, c: C, old: ValueId, new: Val) {
        let part = match self.origins[old] {
            Origin::Data => Part::Data(new),
            _ => Part::Made(new),
        };
        self.set(c, old, part);
    }
    fn no_operand(&mut self, code: &Foreign, loc: Loc, what: &str) -> Option<Val> {
        if !self.failed {
            let at = Span::at(loc, code.width());
            let what = text!("{what} as an operand in {}", code.name());
            self.s
                .diags
                .push(Diag::unsupported(at, what, "pass the resource itself"));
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

/// Whether something of the value comes from code of the target. No construct can choose between such values.
pub(super) fn is_made(o: &Origin) -> bool {
    match o {
        Origin::Made(_) => true,
        Origin::Parts(p) => p.iter().any(is_made),
        _ => false,
    }
}
