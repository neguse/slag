//! The functions of a library that code outside of the program calls.
//!
//! Nobody has prepared anything when such a function starts, as an entry point does for the functions that it calls.
//! So a function that relies on that is reported.

use crate::{Expansion, Instance, Start};
use slag_base::{Diag, List, Loc, Set, Span, Text, list, text};
use slag_ir::*;
use slag_sema::{Res, World};

/// A function that the program gives to others.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Export {
    pub func: TermId,
    /// The stages in which the target has all that it uses, as bits.
    pub stages: u32,
}

impl Expansion {
    /// Copies these functions after everything that the entry points use.
    pub(crate) fn exports(&mut self, w: &mut World) -> Res<()> {
        while let Some(&e) = self.program.exports.get(self.exports_done) {
            let only = Stage::ALL.iter().copied();
            let mut only = only.filter(|&s| e.stages >> s as u32 & 1 != 0);
            let stage = only.next().filter(|_| only.next().is_none());
            if stage != self.stage {
                self.functions(w)?;
                self.leave_stage(w);
                self.stage = stage;
            }
            w.settle(|w| self.instance(w, exported(e.func)))?;
            self.exports_done += 1;
        }
        self.functions(w)
    }
    /// The copy of an exported function, if there is one already.
    pub(crate) fn exported_instance(&self, w: &mut World, func: TermId) -> Option<FuncId> {
        // This was asked for the copy, so the answer is known.
        let func = w.agreed_callee(func).ok()?;
        self.known_instance(&exported(w.instance_key(func)))
    }
    /// Marks the copies, so that nothing changes them for the sake of their calls here.
    pub(crate) fn mark_exports(&mut self, w: &mut World) {
        // A constant has the same value whenever somebody computes it, so such a function can do that itself.
        let is_set_once = |s: &&Start| {
            s.func
                .is_some_and(|f| !w.is_constant(s.sym) || !self.only_calculates(w, f))
        };
        let starts = self.starts.iter().filter(is_set_once);
        let starts: Set<GlobalId> = starts.map(|s| s.global).collect();
        for e in self.program.exports.clone() {
            let Some(f) = self.exported_instance(w, e.func) else {
                continue;
            };
            if let Some(o) = self.obstacle(w, f, e.stages, &starts) {
                let func = &self.module.funcs[f];
                let name = w.name(func.name);
                let what = text!("the exported function '{name}' in the code of a library");
                let mut d = Diag::unsupported(func.span, what, o.help).here(o.what);
                if !o.at.is_unknown() {
                    d = d.note(Span::at(o.at, 1), "this needs it");
                }
                w.diags.push(d);
            }
            self.module.funcs[f].inline = Inline::Exported(e.stages);
        }
    }
    /// Finds out why nobody outside can call a function.
    fn obstacle(
        &self,
        w: &World,
        f: FuncId,
        stages: u32,
        starts: &Set<GlobalId>,
    ) -> Option<Obstacle> {
        let other = "let a shader of this program call it instead";
        let obstacle = |at: Loc, what: Text, help: &str| Obstacle {
            what,
            help: help.into(),
            at,
        };
        let m = &self.module;
        let func = &m.funcs[f];
        let mut given = func.body.params().iter().map(|v| func.body.values[v]);
        // A resource by itself can come in, and no language has a place for one that goes out.
        let is_state = |t: Type| matches!(t, Type::RayQuery { .. } | Type::HitObject);
        let is_refused = |t: TypeId| match m.ty(t) {
            Type::Ptr { to, .. } => m.has_resource(to),
            _ => contains(&m.types, &m.structs, t, is_state),
        };
        if given.any(is_refused) || m.has_resource(func.result) {
            let what = "it changes or gives a resource, or takes the state of a ray";
            return Some(obstacle(Loc::NONE, what.into(), other));
        }
        let mut seen = Set::from_iter([f]);
        let mut open = list![f];
        while let Some(f) = open.pop() {
            if self.stage_dependent.contains(&f) && !stages.is_power_of_two() {
                let what = "what it does depends on the stage that calls it";
                return Some(obstacle(Loc::NONE, what.into(), other));
            }
            let body = &m.funcs[f].body;
            for (id, i) in body.insts.iter() {
                if i.op.names_function() && seen.insert(FuncId(i.data)) {
                    open.push(FuncId(i.data));
                }
                if i.op == Op::SystemValue
                    && let Some(s) = System::ALL.get(i.data as usize)
                {
                    let what = text!("only an entry point has the value '{}'", s.name());
                    return Some(obstacle(i.loc, what, "take the value as a parameter"));
                }
                for c in body.args(id).iter().filter_map(|a| a.as_const()) {
                    let Const::Global(g) = *m.consts.get(c) else {
                        continue;
                    };
                    let global = &m.globals[g];
                    let name = w.name(global.name);
                    if starts.contains(&g) {
                        let what =
                            text!("only an entry point computes the first value of '{name}'");
                        let help =
                            text!("give '{name}' a value that is known before the program runs");
                        return Some(obstacle(i.loc, what, &help));
                    }
                    if self.is_exchanged(g) {
                        let what =
                            text!("only an entry point exchanges '{name}' with another stage");
                        let help = "take the value as a parameter, or give it as a result";
                        return Some(obstacle(i.loc, what, help));
                    }
                    if global.exchange.is_some()
                        || global.kind == GlobalKind::Static && m.has_resource(global.ty)
                    {
                        let what = text!("an entry point has to set the variable '{name}' first");
                        return Some(obstacle(i.loc, what, other));
                    }
                }
            }
        }
        None
    }
}

/// What a function gets from an entry point that nobody outside can give, and what to do about it.
struct Obstacle {
    what: Text,
    help: Text,
    /// Where the function needs it, if that is one place.
    at: Loc,
}

/// Nothing is known about the arguments.
pub(crate) fn exported(func: TermId) -> Instance {
    Instance::new(func, List::new())
}
