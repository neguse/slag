//! The check of a module, one step after another.
//!
//! A call can end after every step, and the next one goes on with the step that follows.
//! No step begins a second time, so it changes no answer how often a request was interrupted.

use crate::checked::Before;
use crate::{Front, Job, forget_ways, load};
use slag_base::{List, Stop};
use slag_ir::Sym;
use slag_sema::ModuleId;

/// What comes next. A number is a place in one of the lists of [`Checking`].
#[derive(Clone, Copy)]
enum Step {
    Declaration(usize),
    /// What a module says besides its declarations.
    Rest,
    Code(usize),
    /// What shows when all code of the module is known.
    Whole,
    Derivatives(usize),
    /// What the first derivatives have made can be wrong for the next ones.
    Repeated(usize),
    Texts,
}

/// A module on its way.
pub(crate) struct Checking {
    module: ModuleId,
    next: Option<Step>,
    declarations: List<Sym>,
    /// Everything that has code. A body can declare types and variables with code of their own, which come to the end.
    code: List<Sym>,
    /// How many declarations there were when somebody looked for code.
    known: usize,
    before: Before,
}

impl Checking {
    pub(crate) fn bytes(&self) -> usize {
        let Checking {
            module: _,
            next: _,
            declarations,
            code,
            known: _,
            before: _,
        } = self;
        declarations.bytes() + code.bytes()
    }
}

impl Front {
    pub(crate) fn begin(&self, module: ModuleId) -> Checking {
        Checking {
            module,
            next: Some(Step::Declaration(0)),
            declarations: self.world.declared_in(module),
            code: List::new(),
            known: 0,
            before: self.before(),
        }
    }
    /// Does one step. Gives `false` after the last one.
    pub(crate) fn step(&mut self, c: &mut Checking, job: &Job) -> Result<bool, Stop> {
        let Some(step) = c.next else {
            return Ok(false);
        };
        let m = c.module;
        let (w, bodies) = (&mut self.world, &mut self.bodies);
        w.checking = Some(m);
        c.next = match step {
            Step::Declaration(i) => Some(match c.declarations.get(i) {
                Some(&s) => {
                    w.run(|w| w.check_declaration(s))?;
                    Step::Declaration(i + 1)
                }
                None => Step::Rest,
            }),
            Step::Rest => {
                w.run(|w| w.check_rest(m))?;
                c.code = w.run(|w| load::functions(w, m, 0))?;
                c.known = w.syms.len();
                Some(Step::Code(0))
            }
            Step::Code(i) => Some(match c.code.get(i) {
                Some(&s) => {
                    w.run(|w| bodies.get(w, s).map(|_| ()))?;
                    if i + 1 == c.code.len() {
                        let from = core::mem::replace(&mut c.known, w.syms.len());
                        c.code.extend(w.run(|w| load::functions(w, m, from))?);
                    }
                    Step::Code(i + 1)
                }
                None => Step::Whole,
            }),
            Step::Whole => {
                self.check_whole(m)?;
                // Bodies with mistakes have holes, and what gets lost there says nothing.
                (!self.has_errors(job)).then_some(Step::Derivatives(0))
            }
            Step::Derivatives(i) => match c.code.get(i) {
                Some(&s) => {
                    w.run(|w| slag_expand::check_derivatives(w, bodies, s))?;
                    Some(Step::Derivatives(i + 1))
                }
                None => {
                    let mut found = self.new_messages();
                    let is_right = !found.has_errors();
                    self.messages.append(&mut found);
                    Some(if is_right {
                        Step::Repeated(0)
                    } else {
                        Step::Texts
                    })
                }
            },
            Step::Repeated(i) => Some(match c.code.get(i) {
                Some(&s) => {
                    w.run(|w| slag_expand::check_repeated(w, bodies, s))?;
                    Step::Repeated(i + 1)
                }
                None => {
                    let mut found = self.new_messages();
                    self.messages.append(&mut found);
                    Step::Texts
                }
            }),
            Step::Texts => {
                if !self.has_errors(job) {
                    for &s in &c.code {
                        if let Some(f) = self.world.run(|w| self.bodies.get(w, s))? {
                            self.texts.extend(load::texts_in(&self.world, &f.body));
                        }
                    }
                    self.note(m, &c.before);
                }
                None
            }
        };
        Ok(true)
    }
    /// Checks what can only be judged when all functions of a module are known.
    fn check_whole(&mut self, m: ModuleId) -> Result<(), Stop> {
        self.world.run(|w| w.check_needs(m))?;
        self.world.run(|w| self.bodies.check_writes(w))?;
        let mut found = self.new_messages();
        let mut has_holes = self.has_holes || found.iter().any(slag_lower::leaves_hole);
        if !has_holes {
            self.world.run(|w| w.check_hidden_fields(m))?;
            self.world.run(|w| self.bodies.check_globals(w, m))?;
            found.append(&mut self.new_messages());
            has_holes = found.iter().any(slag_lower::leaves_hole);
        }
        if has_holes {
            forget_ways(&mut found);
        }
        self.messages.append(&mut found);
        Ok(())
    }
}
