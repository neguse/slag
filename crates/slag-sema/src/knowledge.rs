//! What a declaration knows about the types that can be named in it: which names mean the same type, and what has been promised about each.
//!
//! `where T == U`, and `__constraint A == B` in an interface, make different terms mean one type.
//! [`World::canon`] gives the best of these terms. It depends on the declaration around, because the same parameter means something else elsewhere.
//!
//! Whatever is said is looked at once. An equation becomes a rule that puts the better name in the place of the other one, after the parts of both have got their best names.
//! When a part gets a better name later, what was said about the names that are built with it is said again, and so it reaches their new names.
//! Knowledge therefore only grows, and constraints that build on each other in a circle cost no more than others.
//!
//! An interface speaks about every type that is named through one that conforms to it, and such names can go on for ever, as in `T.Next.Next.Next`.
//! What it says about them waits until somebody asks for such a name.
//!
//! The text of a constraint can ask for the same types as whoever needs the constraint.
//! Therefore nothing is read while something is taken in or searched here. What needs an unread constraint stops, and starts again when that has been read.
//! Otherwise the text would be judged by what happens to be known halfway.

use crate::conform::MAX_INHERITED;
use crate::world::*;
use slag_base::{List, Map, Set, Stop};
use slag_ir::{ListId, Sym, Term, TermId};

/// An interface to which a type conforms because something says so.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Promise {
    pub scope: Sym,
    /// What the members of the interface see.
    pub args: ListId,
    /// The interface with its arguments.
    pub interface: TermId,
    pub proof: TermId,
}

/// To what a type is said to conform.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Bound {
    Interface(TermId),
    /// What stands behind an associated type, for those that see these arguments. Only questions about the type need it, so it is not read before.
    Base(Sym, ListId),
}

#[derive(Clone, Copy, Debug)]
enum Said {
    /// Two names mean the same type.
    Same(TermId, TermId),
    Conforms {
        ty: TermId,
        bound: Bound,
        proof: TermId,
    },
    /// An interface says something to those that see these arguments, which end with a type and the proof that it conforms.
    /// It can be about any type that is named through that one.
    Claim {
        claim: Sym,
        args: ListId,
        proof: TermId,
        is_asked: bool,
    },
    /// Something in this name has a better name, or has been promised something new.
    Changed(TermId),
    /// More has been promised about a type after somebody had asked for that.
    More(TermId),
}

/// How much is known about the names that go through a type.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Debug)]
enum Opened {
    /// Nothing, because nobody has used such a name.
    #[default]
    No,
    /// What is about names whose owners have been opened too. An equation leads to such names without anybody asking for them, and opening more for each would not end.
    Named,
    /// Everything that the interfaces of the type say.
    Asked,
}

/// What is known about one type, found by its name.
#[derive(Clone, Default, Debug)]
struct About {
    /// The name to use in the place of this one.
    better: Option<TermId>,
    /// What the type is, when that can only be said with names that go through it, as in `T.A == Box<T.A.B>`.
    form: Option<TermId>,
    /// What the type is said to conform to, each with the proof, as far as nobody has looked at it.
    given: List<(Bound, TermId)>,
    /// The others. They are in `promises`, with all that they inherit from.
    taken: List<(Bound, TermId)>,
    promises: List<Promise>,
    opened: Opened,
    /// What can only be looked at when the type is open.
    waiting: List<Said>,
    /// The names that are built with this one and about which something was said.
    builds: List<TermId>,
    /// Whether the names that this one is built with know of it.
    is_noted: bool,
    /// Whether an answer builds on what was promised so far.
    is_read: bool,
    /// How much was known when it was looked at what the form of the type says about it.
    met: u32,
}

/// How sure it is that a name is the best one.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Sure {
    Yes,
    /// A constraint is missing that has not been read yet.
    Draft,
    /// It is still being searched, or builds on something that is. A name that leads back to itself stays as it is.
    No,
}

/// The best name that was found for a term.
#[derive(Clone, Copy, Debug)]
struct Best {
    name: TermId,
    version: u32,
    /// Names that are not sure hold for one search only. The next one can know more.
    search: u32,
    is_asked: bool,
    sure: Sure,
}

/// What is known in one declaration.
#[derive(Clone, Default, Debug)]
pub(crate) struct Knowledge {
    said: List<Said>,
    /// How many entries of `said` have been looked at.
    done: usize,
    /// What cannot be taken in before a constraint has been read.
    unread: List<Said>,
    /// Whether one of these constraints is being read. Its text gets answers without the others, because reading them all inside of each other could go as deep as there are constraints.
    is_reading: bool,
    /// Whether something is being taken in or searched.
    is_used: bool,
    about: Map<TermId, About>,
    best: Map<TermId, Best>,
    /// Goes up when answers that were given can have changed.
    version: u32,
    /// How many times something was taken in or searched.
    search: u32,
    has_equations: bool,
    /// How many constraints have been read since something was asked for the first time.
    constraints: u32,
}

impl Knowledge {
    pub fn bytes(&self) -> usize {
        let Knowledge {
            said,
            done: _,
            unread,
            is_reading: _,
            is_used: _,
            about,
            best,
            version: _,
            search: _,
            has_equations: _,
            constraints: _,
        } = self;
        let about: usize = about.bytes() + about.values().map(About::bytes).sum::<usize>();
        said.bytes() + unread.bytes() + about + best.bytes()
    }
}

impl About {
    fn bytes(&self) -> usize {
        let About {
            better: _,
            form: _,
            given,
            taken,
            promises,
            opened: _,
            waiting,
            builds,
            is_noted: _,
            is_read: _,
            met: _,
        } = self;
        given.bytes() + taken.bytes() + promises.bytes() + waiting.bytes() + builds.bytes()
    }
}

/// The version of answers that hold for none.
const NEVER: u32 = u32::MAX;

impl World {
    /// The term that stands for all terms which mean the same type here.
    pub fn canon(&mut self, cx: GenericsId, t: TermId) -> Res<TermId> {
        if !self.is_open(t) {
            return Ok(t);
        }
        if self.is_being_filled(cx) {
            self.read_draft();
        }
        if !self.terms.has_proj(t) && !self.has_equations(cx) {
            return Ok(t);
        }
        self.search(cx, |w| w.best_name(cx, t, true))
    }
    /// Whether two terms mean the same type in the declaration that has these parameters.
    pub fn equal(&mut self, cx: GenericsId, a: TermId, b: TermId) -> Res<bool> {
        if self.same_type(a, b) {
            return Ok(true);
        }
        let (x, y) = (self.canon(cx, a)?, self.canon(cx, b)?);
        Ok((x, y) != (a, b) && self.same_type(x, y))
    }
    /// What has been promised about a type. It has to have its best name.
    pub(crate) fn promised(&mut self, cx: GenericsId, name: TermId) -> Res<List<Promise>> {
        self.search(cx, |w| {
            w.meet(cx, name)?;
            w.take_promises(cx, name, true)
        })?;
        let about = self.about(cx, name);
        about.is_read = true;
        Ok(about.promises.clone())
    }
    /// The declared type that a name stands for, if it is not known by that name.
    pub(crate) fn form_of(&mut self, cx: GenericsId, name: TermId) -> Option<TermId> {
        let key = self.key_of(name);
        self.known_in(cx).about.get(&key)?.form
    }
    /// Takes in a constraint that has just been read.
    pub(crate) fn learn(&mut self, cx: GenericsId, at: usize) {
        if self.knowledge.contains_key(&cx)
            && let Some(said) = self.said_by(cx, at)
        {
            let k = self.known_in(cx);
            k.has_equations |= matches!(said, Said::Same(..));
            k.constraints += 1;
            k.said.push(said);
        }
        self.news += 1;
        self.end_drafts();
    }
    /// A number that changes when what was found out about types with parameters can have changed.
    pub(crate) fn known_version(&self, cx: GenericsId) -> u32 {
        self.knowledge.get(&cx).map_or(0, |k| k.version)
    }
    /// Whether something can say here that two types are equal.
    fn has_equations(&mut self, cx: GenericsId) -> bool {
        self.equal_constraints > 0 || self.known_in(cx).has_equations
    }
    /// An interface with all that it inherits from, each with the proof that the type conforms to it.
    pub(crate) fn inherited(
        &mut self,
        interface: TermId,
        ty: TermId,
        proof: TermId,
    ) -> Res<List<Promise>> {
        let mut out: List<Promise> = List::new();
        let mut todo = List::from([(interface, proof, 0)]);
        while let Some((interface, proof, up)) = todo.pop() {
            let Term::Ref { sym, .. } = self.terms.get(interface) else {
                continue;
            };
            // Proofs lie in each other as interfaces do, and one that is too large has become an error.
            if self.kind(sym) != Kind::Interface
                || proof == TermId::ERROR
                || out.iter().any(|p| p.interface == interface)
            {
                continue;
            }
            let args = self.inside(interface, ty, proof);
            out.push(Promise {
                scope: sym,
                args,
                interface,
                proof,
            });
            let next = todo.len();
            for b in List::from(self.children_of(sym)) {
                if self.kind(b) == Kind::Base {
                    if up + 1 == MAX_INHERITED {
                        self.has_too_many_bases = true;
                        break;
                    }
                    let is_read = matches!(self.types.get(&b), Some(Fact::Done(_) | Fact::Busy));
                    if !is_read && self.in_use > 0 {
                        return self.wait_for(Ask::Type(b));
                    }
                    let base = self.type_of(b)?;
                    let base = self.fill(base, args)?;
                    let proof = self.terms.add(Term::Proj {
                        witness: proof,
                        req: b,
                        args: ListId::EMPTY,
                    });
                    todo.insert(next, (base, proof, up + 1));
                }
            }
        }
        Ok(out)
    }

    fn known_in(&mut self, cx: GenericsId) -> &mut Knowledge {
        let at = match self.knowledge.index_of(&cx) {
            Some(at) => at,
            None => {
                let all = 0..self.generics_table[cx].params.len();
                let said: List<Said> = all.filter_map(|at| self.said_by(cx, at)).collect();
                let has_equations = said.iter().any(|s| matches!(s, Said::Same(..)));
                self.knowledge.intern_with(cx, || Knowledge {
                    said,
                    has_equations,
                    ..Knowledge::default()
                })
            }
        };
        self.knowledge.value_at_mut(at)
    }
    fn about(&mut self, cx: GenericsId, name: TermId) -> &mut About {
        let key = self.key_of(name);
        let about = &mut self.known_in(cx).about;
        about.get_or_insert_with(key, About::default)
    }
    /// What a name is found by. A type stays the same when there are other proofs for its arguments.
    fn key_of(&mut self, name: TermId) -> TermId {
        match self.terms.get(name) {
            Term::Ref { .. } | Term::Pack(_) | Term::Dyn(_) => self.without_proofs(name),
            _ => name,
        }
    }
    /// What a generic parameter says, if it has been read.
    fn said_by(&mut self, cx: GenericsId, at: usize) -> Option<Said> {
        let p = self.generics_table[cx].params[at];
        let said = match p.kind {
            ParamKind::Equal { optional: false } => Said::Same(p.subject, p.ty),
            ParamKind::Conforms { optional: false } => Said::Conforms {
                ty: p.subject,
                bound: Bound::Interface(p.ty),
                proof: self.terms.param(at as u32),
            },
            _ => return None,
        };
        (!self.terms.has_error(p.subject) && !self.terms.has_error(p.ty)).then_some(said)
    }

    /// Runs a search until it finds everything that it needs.
    fn search<T>(&mut self, cx: GenericsId, f: impl Fn(&mut World) -> Res<T>) -> Res<T> {
        loop {
            self.look(cx)?;
            match self.using(cx, &f)? {
                Ok(found) => {
                    // Asking can bring up what interfaces say about the names on the way.
                    let k = self.known_in(cx);
                    if k.is_used || k.said.is_empty() {
                        return Ok(found);
                    }
                }
                Err(ask) => self.answer_first(ask)?,
            }
        }
    }
    /// Runs something while nothing is read. When it cannot do without that, this gives the question that has to be answered before it can start again.
    fn using<T>(
        &mut self,
        cx: GenericsId,
        f: impl FnOnce(&mut World) -> Res<T>,
    ) -> Res<Result<T, Ask>> {
        let k = self.known_in(cx);
        if k.is_used {
            return f(self).map(Ok);
        }
        k.is_used = true;
        k.search += 1;
        self.in_use += 1;
        let (len, reads, drafts) = (self.diags.len(), self.partial_reads, self.drafts.reads);
        let r = f(self);
        self.in_use -= 1;
        self.known_in(cx).is_used = false;
        if self.in_use == 0
            && matches!(r, Err(Stop::Deep))
            && let Some((ask, _)) = self.waiting.take()
        {
            self.stopped.clear();
            self.diags.truncate(len);
            self.partial_reads = reads;
            self.drafts.reads = drafts;
            return Ok(Err(ask));
        }
        r.map(Ok)
    }
    /// Takes in everything that has been said.
    fn look(&mut self, cx: GenericsId) -> Res<()> {
        let k = self.known_in(cx);
        if k.said.is_empty() && k.unread.is_empty() {
            return Ok(());
        }
        if k.is_used {
            self.read_draft();
            return Ok(());
        }
        let is_outermost = self.is_at_rest();
        loop {
            self.looking += 1;
            let drafts = self.drafts.reads;
            let r = self.look_at_all(cx);
            self.looking -= 1;
            if self.drafts.reads != drafts {
                self.end_drafts();
            }
            r?;
            if self.known_in(cx).unread.is_empty() {
                return Ok(());
            }
            if !is_outermost || self.unread_claims.is_empty() {
                self.read_draft();
                return Ok(());
            }
            self.read_last_claims()?;
        }
    }
    fn look_at_all(&mut self, cx: GenericsId) -> Res<()> {
        let (mut at, mut has_news) = (0, false);
        loop {
            // What needs no reading comes first, so that every text is judged by all of it.
            while let Some(&said) = {
                let k = self.known_in(cx);
                k.said.get(k.done)
            } {
                self.meter.work(4);
                let is_taken = self.using(cx, |w| w.look_at(cx, said))?.unwrap_or(false);
                let k = self.known_in(cx);
                k.done += 1;
                if !is_taken {
                    k.unread.push(said);
                }
            }
            let k = self.known_in(cx);
            k.said.clear();
            k.done = 0;
            if k.is_reading {
                return Ok(());
            }
            let Some(&said) = k.unread.get(at) else {
                if !core::mem::take(&mut has_news) {
                    return Ok(());
                }
                at = 0;
                continue;
            };
            k.is_reading = true;
            let r = self.read_for(cx, said);
            let k = self.known_in(cx);
            k.is_reading = false;
            if r? {
                k.unread.remove(at);
                // The one before may have waited for this one. When constraints are written backwards, this way each of them is read twice, and not as often as there are others.
                at = at.saturating_sub(1);
                has_news = true;
            } else {
                at += 1;
            }
        }
    }
    /// Reads what something needs and takes it in. Gives `false` when that cannot be read yet.
    fn read_for(&mut self, cx: GenericsId, said: Said) -> Res<bool> {
        loop {
            match self.using(cx, |w| w.look_at(cx, said))? {
                Ok(is_taken) => return Ok(is_taken),
                Err(ask) => self.answer_first(ask)?,
            }
        }
    }
    /// Takes in one thing. Gives `false` when a constraint that it needs cannot be read yet.
    ///
    /// This can stop anywhere and is done once more then, so everything that it changes has to come after the last question.
    fn look_at(&mut self, cx: GenericsId, said: Said) -> Res<bool> {
        match said {
            Said::Same(a, b) => self.unite(cx, a, b)?,
            Said::Conforms { ty, bound, proof } => {
                let ty = self.norm(ty)?;
                self.promise(cx, ty, bound, proof)?;
            }
            Said::Claim {
                claim,
                args,
                proof,
                is_asked,
            } => {
                let Some(c) = self.claim(claim)? else {
                    return Ok(false);
                };
                let subject = self.fill(c.subject, args)?;
                let bound = self.fill(c.bound, args)?;
                if self.terms.has_error(subject) || self.terms.has_error(bound) {
                    return Ok(true);
                }
                if !c.equal || !is_asked {
                    let count = self.known_in(cx).said.len();
                    let mut owner = self.unopened(cx, subject)?;
                    if owner.is_none() && c.equal {
                        owner = self.unopened(cx, bound)?;
                    }
                    if self.put_behind(cx, said, count) {
                        return Ok(true);
                    }
                    if let Some(owner) = owner {
                        self.about(cx, owner).waiting.push(said);
                        return Ok(true);
                    }
                }
                if c.equal {
                    self.unite(cx, subject, bound)?;
                } else {
                    let proof = self.terms.add(Term::Proj {
                        witness: proof,
                        req: claim,
                        args: ListId::EMPTY,
                    });
                    self.promise(cx, subject, Bound::Interface(bound), proof)?;
                }
            }
            Said::Changed(name) => self.say_again(cx, name),
            Said::More(name) => {
                let count = self.known_in(cx).said.len();
                self.take_promises(cx, name, false)?;
                let is_taken = self.about(cx, name).given.is_empty();
                return Ok(is_taken || self.put_behind(cx, said, count));
            }
        }
        Ok(true)
    }
    /// Lets something wait for what its own search has brought up, because the names in it can change by that.
    ///
    /// `count` is how much had been said when the search began.
    fn put_behind(&mut self, cx: GenericsId, said: Said, count: usize) -> bool {
        let all = &mut self.known_in(cx).said;
        let has_news = all.len() != count;
        if has_news {
            all.push(said);
        }
        has_news
    }
    /// Says once more what is known about a name, for the case that it is no longer the best one.
    fn say_again(&mut self, cx: GenericsId, name: TermId) {
        let old = core::mem::take(self.about(cx, name));
        let said = &mut self.known_in(cx).said;
        let other = old.better.into_iter().chain(old.form);
        said.extend(other.map(|other| Said::Same(name, other)));
        let given = old.taken.iter().chain(&old.given);
        said.extend(given.map(|&(bound, proof)| Said::Conforms {
            ty: name,
            bound,
            proof,
        }));
        said.extend(old.waiting);
        said.extend(old.builds.into_iter().map(Said::Changed));
    }
    /// Makes one of two names stand for both.
    fn unite(&mut self, cx: GenericsId, a: TermId, b: TermId) -> Res<()> {
        let count = self.known_in(cx).said.len();
        let names = (self.best_name(cx, a, false)?, self.best_name(cx, b, false)?);
        if self.put_behind(cx, Said::Same(a, b), count) {
            return Ok(());
        }
        let (a, b) = names;
        if self.same_type(a, b) || !self.is_open(a) && !self.is_open(b) {
            return Ok(());
        }
        let Some(pairs) = self.differences(a, b) else {
            // Each use of the declaration is reported, and inside of it nothing follows from this.
            return Ok(());
        };
        if pairs[..] != [(a, b)] {
            self.say_same(cx, &pairs);
            return Ok(());
        }
        let (mut better, mut worse) = match self.rank(cx, a)? < self.rank(cx, b)? {
            true => (a, b),
            false => (b, a),
        };
        // A rule that puts a name into itself would never come to an end.
        if self.is_built_with(cx, better, worse)? {
            core::mem::swap(&mut better, &mut worse);
            if !self.is_placeholder(worse)
                && let Some(old) = self.about(cx, better).form.replace(worse)
                && let Some(pairs) = self.differences(old, worse)
            {
                self.say_same(cx, &pairs);
            }
        }
        self.say_again(cx, worse);
        self.note_parts(cx, worse)?;
        self.about(cx, worse).better = Some(better);
        self.known_in(cx).version += 1;
        self.end_drafts();
        Ok(())
    }
    fn say_same(&mut self, cx: GenericsId, pairs: &[(TermId, TermId)]) {
        let new = pairs.iter().map(|&(a, b)| Said::Same(a, b));
        self.known_in(cx).said.extend(new);
    }
    /// The types that have to be the same for two others to be. `None` when these never are.
    ///
    /// Arguments can share the same types on every level, so each pair is looked at once.
    fn differences(&self, a: TermId, b: TermId) -> Option<List<(TermId, TermId)>> {
        let (mut todo, mut seen) = (List::from([(a, b)]), Set::new());
        let mut out = List::new();
        while let Some((a, b)) = todo.pop() {
            if a == b || !seen.insert((a, b)) {
                continue;
            }
            match (self.declared_type(a), self.declared_type(b)) {
                (Some((x, _)), Some((y, _))) if x != y => return None,
                (Some((_, x)), Some((_, y))) => {
                    let (x, y) = (self.terms.list(x), self.terms.list(y));
                    if x.len() != y.len() {
                        return None;
                    }
                    let pairs = x.iter().copied().zip(y.iter().copied());
                    todo.extend(pairs.filter(|p| !self.is_proof(p.0)).rev());
                }
                // A type that is an argument of itself would have no end.
                _ if self.is_argument(a, b) || self.is_argument(b, a) => return None,
                _ => out.push((a, b)),
            }
        }
        Some(out)
    }
    /// The declaration of a type and its arguments, when both are known. Types that are no declarations have none.
    fn declared_type(&self, t: TermId) -> Option<(Sym, ListId)> {
        match self.terms.get(t) {
            // The program can give an `extern` type another name.
            Term::Ref { sym, .. } if self.has(sym, flag::EXTERN) => None,
            Term::Ref { sym, args } if self.kind(sym).is_type() => Some((sym, args)),
            Term::Scalar(_) | Term::AddressNumber { .. } | Term::String => {
                Some((Sym::NONE, ListId::EMPTY))
            }
            // How many elements an expansion makes is not known.
            Term::Pack(items)
                if !self
                    .terms
                    .list(items)
                    .iter()
                    .any(|&t| matches!(self.terms.get(t), Term::Expand { .. })) =>
            {
                Some((Sym::NONE, items))
            }
            _ => None,
        }
    }
    /// Whether a type stands somewhere in the arguments of another one.
    fn is_argument(&self, part: TermId, whole: TermId) -> bool {
        // Arguments can share the same types on every level, so each one is looked at once.
        let (mut open, mut seen) = (List::from([whole]), Set::new());
        while let Some(t) = open.pop() {
            let term = self.terms.get(t);
            if matches!(term, Term::Proj { .. }) {
                continue;
            }
            for t in self.terms.parts(term) {
                if t == part {
                    return true;
                }
                if !self.is_proof(t) && seen.insert(t) {
                    open.push(t);
                }
            }
        }
        false
    }
    fn promise(&mut self, cx: GenericsId, ty: TermId, bound: Bound, proof: TermId) -> Res<()> {
        let count = self.known_in(cx).said.len();
        let name = self.best_name(cx, ty, false)?;
        // A type without parameters says by itself to what it conforms.
        if self.put_behind(cx, Said::Conforms { ty, bound, proof }, count) || !self.is_open(name) {
            return Ok(());
        }
        self.note_parts(cx, name)?;
        let about = self.about(cx, name);
        let new = (bound, proof);
        if about.given.contains(&new) || about.taken.contains(&new) {
            return Ok(());
        }
        about.given.push(new);
        if about.is_read || about.opened != Opened::No {
            self.known_in(cx).said.push(Said::More(name));
        }
        Ok(())
    }
    /// Looks at the interfaces to which a type conforms and at all that they inherit from. Those that cannot be read yet stay for the next time.
    ///
    /// Reading what an interface inherits from can lead here, through some other type. Only those that ask for this type need it then, and for them it is a mistake in the program.
    fn take_promises(&mut self, cx: GenericsId, name: TermId, is_asked: bool) -> Res<()> {
        let mut at = 0;
        loop {
            let count = self.known_in(cx).said.len();
            let Some(&next) = self.about(cx, name).given.get(at) else {
                return Ok(());
            };
            let (bound, proof) = next;
            let interface = match bound {
                Bound::Interface(interface) => interface,
                Bound::Base(claim, args) => match self.claim(claim)? {
                    Some(c) => self.fill(c.bound, args)?,
                    None => {
                        at += 1;
                        continue;
                    }
                },
            };
            let mut new = List::new();
            if !self.terms.has_error(interface) && self.find_promise(cx, name, interface)?.is_none()
            {
                if !is_asked && self.is_being_read(interface) {
                    self.partial_reads += 1;
                    at += 1;
                    continue;
                }
                for p in self.inherited(interface, name, proof)? {
                    if self.find_promise(cx, name, p.interface)?.is_none() {
                        new.push(p);
                    }
                }
            }
            if self.known_in(cx).said.len() != count {
                // The names in the interface have brought up something that can change them.
                self.read_draft();
                return Ok(());
            }
            let about = self.about(cx, name);
            if about.given.get(at) != Some(&next) {
                // The arguments of the interface have led to the same type, and that has taken this one.
                at = 0;
                continue;
            }
            about.given.remove(at);
            about.taken.push(next);
            if new.is_empty() {
                continue;
            }
            about.promises.extend(new.iter().copied());
            let (opened, is_read) = (about.opened, about.is_read);
            if opened != Opened::No {
                self.say_claims(cx, &new, opened == Opened::Asked);
            }
            if is_read {
                // Names that go through this one may have been written with a proof that is not the first one any more.
                let builds = core::mem::take(&mut self.about(cx, name).builds);
                let k = self.known_in(cx);
                k.said.extend(builds.into_iter().map(Said::Changed));
                k.version += 1;
                self.end_drafts();
            }
        }
    }
    /// Whether it is not known yet from what an interface inherits, because that is being found out.
    fn is_being_read(&self, interface: TermId) -> bool {
        let (mut todo, mut seen) = (List::from([interface]), Set::new());
        while let Some(t) = todo.pop() {
            if let Term::Ref { sym, .. } = self.terms.get(t)
                && seen.insert(sym)
            {
                for &b in self.children_of(sym) {
                    match self.types.get(&b) {
                        _ if self.kind(b) != Kind::Base => {}
                        Some(Fact::Busy) => return true,
                        Some(&Fact::Done(base)) => todo.push(base),
                        _ => {}
                    }
                }
            }
        }
        false
    }
    /// The proof with which names that go through a type are written.
    fn find_promise(
        &mut self,
        cx: GenericsId,
        name: TermId,
        interface: TermId,
    ) -> Res<Option<TermId>> {
        let Term::Ref { sym, .. } = self.terms.get(interface) else {
            return Ok(None);
        };
        let known = self.about(cx, name).promises.iter();
        let known: List<Promise> = known.copied().filter(|p| p.scope == sym).collect();
        let mut same = known.iter();
        let same = same.position(|p| self.same_type(p.interface, interface));
        // The arguments of the interface can have other names. Those in front of one with the same names count too, because two can have turned out to be equal.
        let others = &known[..same.unwrap_or(known.len())];
        if !others.is_empty() && self.unopened(cx, interface)?.is_none() {
            let wanted = self.best_name(cx, interface, false)?;
            for p in others {
                if self.unopened(cx, p.interface)?.is_none() {
                    let own = self.best_name(cx, p.interface, false)?;
                    if self.same_type(own, wanted) {
                        return Ok(Some(p.proof));
                    }
                }
            }
        }
        Ok(same.map(|at| known[at].proof))
    }
    fn say_claims(&mut self, cx: GenericsId, promises: &[Promise], is_asked: bool) {
        // An interface can build on what the ones that it inherits from say.
        for p in promises.iter().rev() {
            for claim in self.constraints_of(p.scope) {
                let said = if self.is_about_member(claim) {
                    let through = |req| Term::Proj {
                        witness: p.proof,
                        req,
                        args: ListId::EMPTY,
                    };
                    Said::Conforms {
                        ty: self.terms.add(through(self.syms[claim].parent)),
                        bound: Bound::Base(claim, p.args),
                        proof: self.terms.add(through(claim)),
                    }
                } else {
                    Said::Claim {
                        claim,
                        args: p.args,
                        proof: p.proof,
                        is_asked,
                    }
                };
                self.known_in(cx).said.push(said);
            }
        }
    }
    /// Takes in what the interfaces of a type say about the names that go through it.
    fn open_name(&mut self, cx: GenericsId, name: TermId, is_asked: bool) -> Res<()> {
        if !self.is_open(name) {
            return Ok(());
        }
        self.meet(cx, name)?;
        self.take_promises(cx, name, is_asked)?;
        let wanted = match is_asked {
            true => Opened::Asked,
            false => Opened::Named,
        };
        let about = self.about(cx, name);
        if about.opened < wanted {
            about.opened = wanted;
            let waiting = core::mem::take(&mut about.waiting);
            let promises = about.promises.clone();
            self.say_claims(cx, &promises, is_asked);
            self.known_in(cx).said.extend(waiting);
        }
        Ok(())
    }
    /// Takes in what the form of a type says about it.
    fn meet(&mut self, cx: GenericsId, name: TermId) -> Res<()> {
        let term = self.terms.get(name);
        if !matches!(
            term,
            Term::Each { .. } | Term::End { .. } | Term::Branch { .. } | Term::Opened { .. }
        ) {
            return Ok(());
        }
        // An element of a pack conforms when the pack does, and that can still be said.
        let now = self.known_in(cx).constraints + 1;
        if self.about(cx, name).met == now {
            return Ok(());
        }
        let reads = self.partial_reads;
        let mut new = List::new();
        match term {
            Term::Each { pack, out } => {
                for (interface, proofs) in self.promises_about(cx, pack) {
                    new.push((interface, self.terms.each(proofs, out)));
                }
            }
            Term::End { pack, last } => {
                for (interface, proofs) in self.promises_about(cx, pack) {
                    new.push((interface, self.terms.end(proofs, last)));
                }
            }
            // What both types can do does not depend on which one it is.
            Term::Branch {
                pack,
                empty,
                filled,
            } => {
                for f in self.facets(cx, empty)?.iter() {
                    if let Some(a) = f.proof
                        && let Some(b) = self.find_proof(cx, filled, f.term)?
                    {
                        new.push((f.term, self.terms.branch(pack, a, b)));
                    }
                }
            }
            Term::Opened {
                id,
                interface,
                proof: false,
            } => {
                let proof = self.terms.add(Term::Opened {
                    id,
                    interface,
                    proof: true,
                });
                new.push((interface, proof));
            }
            _ => {}
        }
        if self.partial_reads == reads {
            self.about(cx, name).met = now;
        }
        for (interface, proof) in new {
            self.promise(cx, name, Bound::Interface(interface), proof)?;
        }
        Ok(())
    }

    /// The best name for a term as far as is known by now.
    pub(crate) fn best_name(&mut self, cx: GenericsId, t: TermId, is_asked: bool) -> Res<TermId> {
        if !self.is_open(t) || self.is_pack_param(cx, t) {
            return Ok(t);
        }
        let k = self.known_in(cx);
        let (version, search) = (k.version, k.search);
        if let Some(&b) = k.best.get(&t)
            && b.version == version
            && (b.is_asked || !is_asked)
            && (b.sure == Sure::Yes || b.search == search)
        {
            match b.sure {
                Sure::Yes => {}
                Sure::Draft => self.read_draft(),
                Sure::No => self.partial_reads += 1,
            }
            return Ok(b.name);
        }
        let mut best = Best {
            name: t,
            version,
            search,
            is_asked,
            sure: Sure::No,
        };
        k.best.insert(t, best);
        let (reads, drafts) = (self.partial_reads, self.drafts.reads);
        let r = self.find_best_name(cx, t, is_asked);
        if self.partial_reads == reads {
            best.sure = Sure::Yes;
        } else if self.is_draft(reads, drafts) {
            best.sure = Sure::Draft;
        }
        match r {
            Ok(name) => best.name = name,
            Err(_) => best.version = NEVER,
        }
        self.known_in(cx).best.insert(t, best);
        r
    }
    /// Constraints compare the elements of a pack, and never the pack.
    fn is_pack_param(&self, cx: GenericsId, t: TermId) -> bool {
        let Term::Param(i) = self.terms.get(t) else {
            return false;
        };
        let p = self.generics_table[cx].params.get(i as usize);
        p.is_some_and(|p| p.kind.is_pack())
    }
    fn find_best_name(&mut self, cx: GenericsId, t: TermId, is_asked: bool) -> Res<TermId> {
        let name = if let Term::Proj { witness, req, args } = self.terms.get(t) {
            self.best_member(cx, t, (witness, req, args), is_asked)?
        } else if let Some(name) = self.best_of_end(cx, t, is_asked)? {
            name
        } else {
            self.with_parts(t, |w, x| match w.is_proof(x) {
                true => Ok(x),
                false => w.best_name(cx, x, is_asked),
            })?
        };
        let key = self.key_of(name);
        let about = self.known_in(cx).about.get(&key);
        match about.and_then(|a| a.better) {
            Some(better) => self.best_name(cx, better, is_asked),
            None => Ok(name),
        }
    }
    /// The name of a member through the best name of its owner, and what it is when the owner says that.
    fn best_member(
        &mut self,
        cx: GenericsId,
        t: TermId,
        (witness, req, args): (TermId, Sym, ListId),
        is_asked: bool,
    ) -> Res<TermId> {
        let Some((owner, interface)) = self.proven(cx, witness)? else {
            return Ok(t);
        };
        let owner = self.best_name(cx, owner, is_asked)?;
        let count = self.known_in(cx).said.len();
        self.open_name(cx, owner, is_asked)?;
        if self.known_in(cx).said.len() != count {
            // What has just come up can change every name that goes through the owner. The search starts again when it has been taken in.
            self.read_draft();
            return Ok(t);
        }
        let mut own = List::from(self.terms.list(args));
        for x in own.iter_mut() {
            if !self.is_proof(*x) {
                *x = self.best_name(cx, *x, is_asked)?;
            }
        }
        let args = self.terms.add_list(&own);
        // A type that is only known by its name has nothing but promises. Of several proofs the first one stands for all.
        if self.is_placeholder(owner) {
            self.about(cx, owner).is_read = true;
            if let Some(witness) = self.find_promise(cx, owner, interface)? {
                return Ok(self.terms.add(Term::Proj { witness, req, args }));
            }
            // Searching for more would ask for the names through which the owner is named.
            if !is_asked {
                return Ok(t);
            }
        }
        let interface = self.best_name(cx, interface, is_asked)?;
        let Some(witness) = self.find_proof(cx, owner, interface)? else {
            return Ok(t);
        };
        let name = self.terms.add(Term::Proj { witness, req, args });
        let known = self.norm(name)?;
        if known != name {
            return self.best_name(cx, known, is_asked);
        }
        // Only the program says what the member of an `extern` type is. Here nothing but the interface speaks about it.
        if self.find_promise(cx, owner, interface)?.is_none() {
            self.promise(cx, owner, Bound::Interface(interface), witness)?;
        }
        Ok(name)
    }
    /// Whether a term names a type without saying anything about it.
    fn is_placeholder(&self, t: TermId) -> bool {
        matches!(
            self.terms.get(t),
            Term::Param(_)
                | Term::Proj { .. }
                | Term::Each { .. }
                | Term::End { .. }
                | Term::Branch { .. }
                | Term::Opened { .. }
        )
    }
    /// Orders the names of a type. The best one says most about it, and then comes the one with the fewest steps.
    fn rank(&mut self, cx: GenericsId, t: TermId) -> Res<(u32, u32, u32, TermId)> {
        if !self.is_open(t) {
            return Ok((0, 0, 0, t));
        }
        Ok(match self.terms.get(t) {
            Term::Param(i) => (2, 0, i, t),
            Term::Proj { witness, .. } => {
                let (mut steps, mut length) = (1, 0);
                let mut next = self.proven(cx, witness)?;
                while let Some((owner, _)) = next
                    && let Term::Proj { witness, .. } = self.terms.get(owner)
                {
                    steps += 1;
                    next = self.proven(cx, witness)?;
                }
                let mut proof = witness;
                while let Term::Proj { witness, .. } = self.terms.get(proof) {
                    length += 1;
                    proof = witness;
                }
                (3, steps, length, t)
            }
            _ if self.is_placeholder(t) => (3, 0, 0, t),
            _ => (1, 0, 0, t),
        })
    }
    /// The first type in a term through which something is named although nothing is known about such names yet.
    ///
    /// The owners of a type come before the type, because it has no best name before they are open.
    fn unopened(&mut self, cx: GenericsId, t: TermId) -> Res<Option<TermId>> {
        let (mut todo, mut seen) = (List::from([(t, false)]), Set::new());
        while let Some((t, is_owner)) = todo.pop() {
            if is_owner {
                let owner = self.best_name(cx, t, false)?;
                if self.is_open(owner) && self.about(cx, owner).opened == Opened::No {
                    return Ok(Some(owner));
                }
                continue;
            }
            if !self.is_open(t) || !seen.insert(t) {
                continue;
            }
            let term = self.terms.get(t);
            let mut parts: List<TermId> = self.terms.parts(term).collect();
            let mut owner = None;
            if let Term::Proj { witness, args, .. } = term {
                parts = List::from(self.terms.list(args));
                owner = self.proven(cx, witness)?.map(|(owner, _)| owner);
            }
            let parts = parts.iter().rev().filter(|&&x| !self.is_proof(x));
            todo.extend(parts.map(|&x| (x, false)));
            if let Some(owner) = owner {
                todo.push((owner, true));
                todo.push((owner, false));
            }
        }
        Ok(None)
    }
    /// The names with which a name is built directly, as far as they can have better ones.
    fn parts_of(&mut self, cx: GenericsId, name: TermId) -> Res<List<TermId>> {
        let term = self.terms.get(name);
        let mut parts: List<TermId> = self.terms.parts(term).collect();
        if let Term::Proj { witness, args, .. } = term {
            parts = List::from(self.terms.list(args));
            if let Some((owner, interface)) = self.proven(cx, witness)? {
                parts.push(self.best_name(cx, owner, false)?);
                parts.extend(self.terms.parts(self.terms.get(interface)));
            }
        }
        parts.retain(|&x| self.is_open(x) && !self.is_proof(x));
        Ok(parts)
    }
    /// Whether a name is built with another one.
    fn is_built_with(&mut self, cx: GenericsId, name: TermId, part: TermId) -> Res<bool> {
        let (mut todo, mut seen) = (List::from([name]), Set::new());
        while let Some(name) = todo.pop() {
            for x in self.parts_of(cx, name)? {
                if x == part {
                    return Ok(true);
                }
                if seen.insert(x) {
                    todo.push(x);
                }
            }
        }
        Ok(false)
    }
    /// Lets the names with which this one is built know of it, and these let theirs know.
    fn note_parts(&mut self, cx: GenericsId, name: TermId) -> Res<()> {
        let (mut todo, mut names) = (List::from([name]), Set::new());
        let mut new = List::new();
        while let Some(name) = todo.pop() {
            if self.about(cx, name).is_noted || !names.insert(name) {
                continue;
            }
            for part in self.parts_of(cx, name)? {
                new.push((part, name));
                todo.push(part);
            }
        }
        for (part, name) in new {
            self.about(cx, part).builds.push(name);
        }
        for &name in names.iter() {
            self.about(cx, name).is_noted = true;
        }
        Ok(())
    }
}
