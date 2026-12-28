//! What upstream's compiler overlooks when it adds up what functions need.
//!
//! It goes through a module in the order of the source, and looks at a declaration at the latest when it comes to a use of it.
//! At a use of something generic, it first takes what it knows about the needs and only then looks at the declaration.
//! So the first use of a generic function that stands further down counts for nothing.
//!
//! Some code it never looks at.
//! - Variables that one statement declares together, as in `int a = f(), b;`.
//! - The values of a pack, such as the arguments of `printf` behind the format.
//! - The value of a parameter that a call leaves out.
//! - What a constructor does that nobody wrote, as for `S s = {};`.
//! - The body that an interface has for one of its methods.
//!
//! Programs, also upstream's own modules, compile there with mistakes that it overlooks, so here they are warnings.

use crate::uses::{Use, What};
use crate::world::*;
use slag_base::{Code, Diag, List, Map, Set, Severity, Span};
use slag_ir::Sym;

/// What declarations need as upstream sees it.
#[derive(Clone, Default)]
pub(crate) struct Overlooked {
    /// The uses that do not count: what is used, and where.
    uses: Set<(Sym, Span)>,
    /// The modules whose uses have been looked at.
    modules: Set<ModuleId>,
    needs: Map<Sym, Option<NeedId>>,
    /// The mistakes that nobody reports again, because they belong to answers that are kept.
    found: Set<(Code, Span)>,
    /// Questions are answered as upstream would answer them.
    is_asked: bool,
}

impl Overlooked {
    pub fn bytes(&self) -> usize {
        let Overlooked {
            uses,
            modules,
            needs,
            found,
            is_asked: _,
        } = self;
        uses.bytes() + modules.bytes() + needs.bytes() + found.bytes()
    }
}

/// The numbers of the messages that compare what was added up. Others are about the words of one declaration.
const ADDED_UP: [u32; 12] = [
    36100, 36101, 36102, 36104, 36107, 36108, 36110, 36114, 36117, 36118, 36119, 36120,
];

/// The number and the place of a message that says that something needs more than it may.
fn mistake(d: &Diag) -> Option<(Code, Span)> {
    let is_counted = ADDED_UP.iter().any(|&n| d.code == Code::upstream(n));
    (is_counted && d.severity == Severity::Error).then(|| (d.code, d.span()))
}

fn soften(d: &mut Diag) {
    d.severity = Severity::Warning;
    d.notes.push(slag_base::Note {
        code: None,
        message: "'slangc' accepts this, because it overlooks one of the uses".into(),
        span: Span::NONE,
    });
}

impl World {
    /// Whether the question at hand is what upstream sees, and it does not see this use.
    pub(crate) fn is_overlooked(&self, u: &Use) -> bool {
        self.overlooked.is_asked
            && (u.is_hidden
                || matches!(u.what, What::Decl(s) if self.overlooked.uses.contains(&(s, u.span))))
    }
    /// The same for the whole body of a method. Upstream sees only the words before a method of an interface.
    pub(crate) fn hides_body(&self, s: Sym) -> bool {
        self.overlooked.is_asked && self.kind(self.syms[s].parent) == Kind::Interface
    }
    /// Makes warnings of the mistakes in a module that only slag finds. `check` is what has found them.
    pub(crate) fn soften_overlooked(
        &mut self,
        m: ModuleId,
        check: impl FnOnce(&mut World) -> Res<()>,
    ) -> Res<()> {
        let reported = self.diags.iter().chain(self.settled.iter());
        if !reported.into_iter().any(|d| mistake(d).is_some()) {
            return Ok(());
        }
        let mut found = self.as_upstream(m, check)?;
        found.extend(self.overlooked.found.iter().copied());
        for all in [&mut self.diags, &mut self.settled] {
            all.change(|d| {
                if mistake(d).is_some_and(|m| !found.contains(&m)) {
                    soften(d);
                }
            });
        }
        Ok(())
    }
    /// Reports what a check has found about one declaration of a module, as a warning if only slag finds it.
    pub(crate) fn report_mistake(
        &mut self,
        m: ModuleId,
        check: impl Fn(&mut World) -> Res<Option<Diag>>,
    ) -> Res<()> {
        let Some(mut d) = check(self)? else {
            return Ok(());
        };
        if let Some(own) = mistake(&d) {
            let found = self.as_upstream(m, |w| {
                if let Some(d) = check(w)? {
                    w.diags.push(d);
                }
                Ok(())
            })?;
            if !found.contains(&own) {
                soften(&mut d);
            }
        }
        self.diags.push(d);
        Ok(())
    }
    /// The mistakes that a check finds with what upstream sees of a module.
    fn as_upstream(
        &mut self,
        m: ModuleId,
        check: impl FnOnce(&mut World) -> Res<()>,
    ) -> Res<List<(Code, Span)>> {
        self.look_at_modules(m)?;
        let (diags, settled) = (
            core::mem::take(&mut self.diags),
            core::mem::take(&mut self.settled),
        );
        core::mem::swap(&mut self.needs, &mut self.overlooked.needs);
        self.overlooked.is_asked = true;
        let done = check(self);
        self.overlooked.is_asked = false;
        core::mem::swap(&mut self.needs, &mut self.overlooked.needs);
        let now = core::mem::replace(&mut self.diags, diags);
        for d in core::mem::replace(&mut self.settled, settled).iter() {
            if let Some(m) = mistake(d) {
                self.overlooked.found.insert(m);
            }
        }
        done.map(|()| now.iter().filter_map(mistake).collect())
    }
    /// Finds the uses that upstream overlooks in a module and in all that it imports.
    fn look_at_modules(&mut self, m: ModuleId) -> Res<()> {
        let mut open = List::from([m]);
        while let Some(m) = open.pop() {
            let module = &self.modules[m];
            if module.library || module.image.is_some() || self.overlooked.modules.contains(&m) {
                continue;
            }
            open.extend(module.imports.iter().copied());
            self.look_at_module(m)?;
            self.overlooked.modules.insert(m);
        }
        Ok(())
    }
    /// Goes through a module as upstream does: in the order of the source, and from each use to a declaration that it has not looked at yet.
    fn look_at_module(&mut self, m: ModuleId) -> Res<()> {
        struct Open {
            sym: Sym,
            uses: List<(Sym, Span)>,
            next: usize,
        }
        let mut done: Set<Sym> = Set::new();
        // Long chains of calls must not need a deep stack.
        let mut path: List<Open> = List::new();
        let mut declarations = List::from([self.modules[m].root]);
        while let Some(s) = declarations.pop() {
            declarations.extend(self.children_of(s).iter().rev().copied());
            let mut enter = Some(s).filter(|&s| self.is_counted(s, m) && !done.contains(&s));
            loop {
                if let Some(sym) = enter.take() {
                    path.push(Open {
                        sym,
                        uses: self.counted_uses(sym, m)?,
                        next: 0,
                    });
                }
                let Some(top) = path.last_mut() else { break };
                let Some(&(used, place)) = top.uses.get(top.next) else {
                    done.insert(top.sym);
                    path.pop();
                    continue;
                };
                top.next += 1;
                if done.contains(&used) {
                    continue;
                }
                let is_open = path.iter().any(|o| o.sym == used);
                if is_open || self.is_in_generic(used) {
                    self.overlooked.uses.insert((used, place));
                }
                if !is_open {
                    enter = Some(used);
                }
            }
        }
        Ok(())
    }
    /// Whether a function of a module has needs that come from its body.
    fn is_counted(&self, s: Sym, m: ModuleId) -> bool {
        self.uses.contains_key(&s) && self.units[self.syms[s].unit].module == m
    }
    /// The functions of the same module that a function uses, with the places, in the order in which upstream comes to them.
    fn counted_uses(&mut self, s: Sym, m: ModuleId) -> Res<List<(Sym, Span)>> {
        self.meter.work(4);
        self.check(|| 0)?;
        let Some(uses) = self.uses.get(&s) else {
            return Ok(List::new());
        };
        let mut out = List::new();
        let mut open: List<&Use> = uses.iter().rev().collect();
        while let Some(u) = open.pop() {
            match &u.what {
                _ if u.is_hidden => {}
                What::Decl(f) if self.is_counted(*f, m) => out.push((*f, u.span)),
                What::Choice(c) => {
                    // `default` comes last, wherever it stands.
                    let (others, named): (List<_>, List<_>) =
                        c.labels.iter().partition(|l| l.cap.is_none());
                    let mut cases: List<u32> = List::new();
                    for l in named.iter().chain(others.iter()) {
                        if !cases.contains(&l.case) {
                            cases.push(l.case);
                        }
                    }
                    for case in cases.into_iter().rev() {
                        open.extend(c.bodies[case as usize].1.iter().rev());
                    }
                }
                _ => {}
            }
        }
        Ok(out)
    }
    /// Whether a declaration has parameters of its own or stands inside of one that has.
    fn is_in_generic(&self, mut s: Sym) -> bool {
        while !s.is_none() {
            if self.has(s, flag::HAS_GENERICS) {
                return true;
            }
            s = self.syms[s].parent;
        }
        false
    }
}
