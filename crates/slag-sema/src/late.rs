//! When a `static` variable of a function gets its first value.
//!
//! That is when the function reaches the declaration for the first time.
//! Nobody can tell the difference if the value is the same before anything runs, so such a variable starts early, like one outside of functions.
//! That spares the function a question at each run.
//!
//! What a function in the value reads is known only when all bodies are checked.
//! So the body with the declaration has a step that gives the value whenever it could matter, and code for a target has only the steps that do matter.

use crate::tree::*;
use crate::uses::{Use, What, uses_of};
use crate::world::*;
use slag_base::{List, Set, Shared, list};
use slag_ir::{Effect, Mode, Op, Sym, Term, TermId};

impl World {
    /// Whether the first value of a `static` variable depends on when the function reaches the declaration.
    ///
    /// Every body that it can reach has to be checked before.
    pub(crate) fn starts_late(&mut self, s: Sym) -> Res<bool> {
        if let Some(&known) = self.late_starts.get(&s) {
            return Ok(known);
        }
        let is_late = match self.start_function(s)? {
            Some(f) => self.sees_changes(f)?,
            None => false,
        };
        self.late_starts.insert(s, is_late);
        Ok(is_late)
    }
    /// Whether the constant of a type is computed again wherever its name stands, because what it follows from can change.
    ///
    /// The constant of a function keeps the value of the first time, and one outside of both can follow from nothing that changes.
    /// One with `let` is a variable that nobody changes, so it has its value from the start.
    pub fn is_read_anew(&mut self, s: Sym) -> Res<bool> {
        Ok(self.is_constant_of_type(s) && self.starts_late(s)?)
    }
    fn is_constant_of_type(&self, s: Sym) -> bool {
        self.has(s, flag::STATIC)
            && self.has(s, flag::CONST)
            && self.owner(s).is_some()
            && !self.has(s, flag::LIBRARY)
            && self.decl(s).init.is_some()
    }
    /// Whether the code for a target has the value of a `static` variable from the start, although a function has a step that could give it.
    ///
    /// Code that nobody runs is right, too, so that value is checked even if it has to wait.
    pub fn may_start_early(&self, s: Sym) -> bool {
        self.first_runs.contains_key(&s) && self.late_starts.get(&s) != Some(&true)
    }
    /// Whether the question if a variable has its first value is always answered with yes, because it starts early.
    pub fn has_started(&mut self, run: Sym) -> Res<bool> {
        if !self.is_first_run(run) {
            return Ok(false);
        }
        let started = self.first_runs.iter().find(|&(_, &r)| r == run);
        let started = started.map(|(&s, _)| s);
        match started {
            Some(s) => self.starts_early(s),
            None => Ok(false),
        }
    }
    /// Whether the value could depend on when it is calculated. Every function of the program counts, whatever it does.
    pub(crate) fn may_start_late(&mut self, s: Sym) -> Res<bool> {
        // A check that starts again has to come to the same answer.
        if self.first_runs.contains_key(&s) {
            return Ok(true);
        }
        if !self.starts_early(s)? {
            return Ok(false);
        }
        let mut seen = Set::new();
        let mut open = list![s];
        while let Some(s) = open.pop() {
            if seen.insert(s) && self.may_see_changes(s, &mut open)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// The same for the value of one variable. The constants of types that it follows from still have to be asked.
    fn may_see_changes(&mut self, s: Sym, follows_from: &mut List<Sym>) -> Res<bool> {
        if self.written_value(s)?.is_some() {
            return Ok(false);
        }
        // The function that gives the value early reports what is wrong with it.
        let before = core::mem::take(&mut self.diags);
        let checked = match self.decl(s).init {
            Some(_) => self.check_init(s),
            None => self.check_start(s),
        };
        let is_wrong = self.diags.has_errors();
        self.diags = before;
        let Some(Checked { tree: t, value, .. }) = checked?.filter(|_| !is_wrong) else {
            return Ok(false);
        };
        let mut open: List<NodeId> = value.into_iter().collect();
        while let Some(n) = open.pop() {
            let may = match t.nodes[n].kind {
                NodeKind::Global(g) => match self.terms.get(g) {
                    Term::Ref { sym, .. } if self.is_constant_of_type(sym) => {
                        follows_from.push(sym);
                        false
                    }
                    Term::Ref { sym, .. } => {
                        self.first_runs.contains_key(&sym) || self.can_change(sym)?
                    }
                    _ => true,
                },
                NodeKind::Call { func, args } | NodeKind::Access { member: func, args } => {
                    self.is_own_function(func)
                        || !self.uses_arguments_only(func, t.args(args), &t)?
                }
                NodeKind::DefaultArg { func, .. } => self.is_own_function(func),
                _ => false,
            };
            if may {
                return Ok(true);
            }
            open.extend(t.operands(n));
        }
        Ok(false)
    }
    fn is_own_function(&self, func: TermId) -> bool {
        match self.terms.get(func) {
            Term::Ref { sym, .. } | Term::Proj { req: sym, .. } => {
                !self.has(sym, flag::LIBRARY) && !self.is_made(sym)
            }
            _ => false,
        }
    }
    /// Whether a variable outside of functions can hold something else later, or gives access to memory that can.
    fn can_change(&mut self, s: Sym) -> Res<bool> {
        let is_written = self.is_variable(s)
            || self.has(s, flag::SHARED)
            || self.exchange_of(s).is_some_and(|mode| mode != Mode::In)
            || self.ray_space(s).is_some();
        if is_written {
            return Ok(true);
        }
        let mut seen = Set::new();
        let mut open = list![self.type_of(s)?];
        while let Some(t) = open.pop() {
            if !seen.insert(t) {
                continue;
            }
            self.meter.work(1);
            if self.is_writable(t) || self.pointee(t).is_some() {
                return Ok(true);
            }
            if let Some((sym, _)) = self.head_read(t)
                && !self.has(sym, flag::LIBRARY)
            {
                open.extend(self.types_of_parts(sym));
            }
            open.extend(self.terms.parts(self.terms.get(t)));
        }
        Ok(false)
    }
    /// Whether a function reads something that can change, or changes something.
    fn sees_changes(&mut self, f: Sym) -> Res<bool> {
        let mut seen: Set<Sym> = [f].into_iter().collect();
        let mut open = list![f];
        while let Some(f) = open.pop() {
            self.check(|| 0)?;
            let uses = self.uses_inside(f)?;
            let mut todo: List<&Use> = uses.iter().collect();
            while let Some(u) = todo.pop() {
                self.meter.work(1);
                let used = match &u.what {
                    What::Decl(s) => *s,
                    What::Default(f, i) => self.default_function(*f, *i)?,
                    What::Start(part) => match self.start_function(*part)? {
                        Some(f) => f,
                        None => continue,
                    },
                    What::Choice(c) => {
                        todo.extend(c.bodies.iter().flat_map(|b| b.1.iter()));
                        continue;
                    }
                    // Any type can bring the body.
                    What::Asked(_) => return Ok(true),
                    What::Word(word, _) if *word == "discard" => return Ok(true),
                    What::Word(..) => continue,
                };
                let Some(bodies) = self.runs_through(used)? else {
                    return Ok(true);
                };
                open.extend(bodies.into_iter().filter(|&f| seen.insert(f)));
            }
        }
        Ok(false)
    }
    /// The same as [`World::body_uses`], but also for functions of the library.
    fn uses_inside(&mut self, f: Sym) -> Res<Shared<List<Use>>> {
        if !self.has(f, flag::LIBRARY) {
            return self.body_uses(f);
        }
        let checked = self.check_body(f)?;
        Ok(Shared::new(
            checked.map_or(List::new(), |c| uses_of(self, &c)),
        ))
    }
    /// The functions with bodies that a use of the declaration can run. `None` if it shows a change by itself, or if nobody can say what runs.
    fn runs_through(&mut self, s: Sym) -> Res<Option<List<Sym>>> {
        let kind = self.kind(s);
        if matches!(kind, Kind::Global | Kind::Block) {
            // The constant of a function has the value that its own start gives, and the variable of one changes like any other.
            if self.first_runs.contains_key(&s) && self.is_constant(s) {
                return Ok(match self.late_starts.get(&s) {
                    Some(true) => None,
                    Some(false) => Some(List::new()),
                    None => Some(self.start_function(s)?.into_iter().collect()),
                });
            }
            // The constant of a type follows from all that its value follows from, each time that it is read.
            if self.is_constant_of_type(s) {
                return Ok(Some(self.start_function(s)?.into_iter().collect()));
            }
            return Ok((!self.can_change(s)?).then(List::new));
        }
        if !kind.is_callable() {
            return Ok(Some(List::new()));
        }
        if self.kind(self.syms[s].parent) == Kind::Interface || self.is_defined_outside(s) {
            return Ok(None);
        }
        if self.has(s, flag::LIBRARY) {
            let op = self.ops.get(&s).map(|&(op, _)| op);
            return Ok(match op {
                Some(Op::Wave | Op::IsHelper) => None,
                Some(op) => (op.effect() != Effect::Writes).then(List::new),
                None if kind == Kind::Func => Some(list![s]),
                None => Some(List::new()),
            });
        }
        let mut bodies = match kind {
            Kind::Property | Kind::Subscript => self.accessors(s),
            _ => list![s],
        };
        for f in bodies.iter_mut() {
            *f = self.definition_of(*f)?;
            // Nobody has seen the body of another module, and a target can have one of its own.
            let is_written = !self.has(*f, flag::MADE) && !self.is_lambda(*f);
            if is_written && !self.has_common_body(*f) {
                return Ok(None);
            }
        }
        Ok(Some(bodies))
    }
}
