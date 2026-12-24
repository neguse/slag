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

use crate::world::*;
use slag_base::{List, Map, Set};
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

#[derive(Clone, Copy, Debug)]
enum Said {
    /// Two names mean the same type.
    Same(TermId, TermId),
    Conforms {
        ty: TermId,
        interface: TermId,
        proof: TermId,
    },
    /// An interface says something to those that see these arguments, which end with a type and the proof that it conforms.
    Claim {
        claim: Sym,
        args: ListId,
        proof: TermId,
        is_asked: bool,
    },
    /// Something in this name has a better name, or has been promised something new.
    Changed(TermId),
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
    /// Interfaces with the proofs that the type conforms to them, as they were said.
    given: List<(TermId, TermId)>,
    /// How many of them are in `promises`, with all that they inherit from.
    taken: usize,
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

/// The best name that was found for a term.
#[derive(Clone, Copy, Debug)]
struct Best {
    name: TermId,
    version: u32,
    is_asked: bool,
    /// It is being searched. A name that leads back to itself stays as it is.
    is_open: bool,
}

/// What is known in one declaration.
#[derive(Clone, Default, Debug)]
pub(crate) struct Knowledge {
    said: List<Said>,
    /// How many entries of `said` have been looked at.
    done: usize,
    /// Claims that cannot be read yet, because reading them led here.
    unread: List<Said>,
    is_busy: bool,
    about: Map<TermId, About>,
    best: Map<TermId, Best>,
    /// Goes up when answers that were given can have changed.
    version: u32,
    has_equations: bool,
    /// How many constraints have been read since something was asked for the first time.
    constraints: u32,
}

/// The version of answers that hold for none.
const NEVER: u32 = u32::MAX;

impl Knowledge {
    fn next(&self) -> Option<Said> {
        self.said.get(self.done).copied()
    }
}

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
        loop {
            self.look(cx)?;
            let best = self.best_name(cx, t, true)?;
            // Asking can bring up what interfaces say about the names on the way.
            let k = self.known_in(cx);
            if k.is_busy || k.said.is_empty() {
                return Ok(best);
            }
        }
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
        self.meet(cx, name)?;
        loop {
            self.look(cx)?;
            self.take_promises(cx, name, true)?;
            let k = self.known_in(cx);
            if k.is_busy || k.said.is_empty() {
                break;
            }
        }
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
        let mut todo = List::from([(interface, proof)]);
        while let Some((interface, proof)) = todo.pop() {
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
                    let base = self.type_of(b)?;
                    let base = self.fill(base, args)?;
                    let proof = self.terms.add(Term::Proj {
                        witness: proof,
                        req: b,
                        args: ListId::EMPTY,
                    });
                    todo.insert(next, (base, proof));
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
                interface: p.ty,
                proof: self.terms.param(at as u32),
            },
            _ => return None,
        };
        (!self.terms.has_error(p.subject) && !self.terms.has_error(p.ty)).then_some(said)
    }

    /// Looks at everything that has been said.
    ///
    /// Looking at something can lead to questions about the same declaration. They get their answers from what is known by then, because one look inside of another could go as deep as there are constraints.
    fn look(&mut self, cx: GenericsId) -> Res<()> {
        let k = self.known_in(cx);
        if k.is_busy {
            self.read_draft();
            return Ok(());
        }
        if k.said.is_empty() && k.unread.is_empty() {
            return Ok(());
        }
        k.is_busy = true;
        self.looking += 1;
        let drafts = self.drafts.reads;
        let r = self.look_at_all(cx);
        self.looking -= 1;
        self.known_in(cx).is_busy = false;
        if self.drafts.reads != drafts {
            self.end_drafts();
        }
        r
    }
    fn look_at_all(&mut self, cx: GenericsId) -> Res<()> {
        loop {
            let k = self.known_in(cx);
            k.said.extend(core::mem::take(&mut k.unread));
            while let Some(said) = self.known_in(cx).next() {
                self.meter.work(4);
                self.look_at(cx, said)?;
                self.known_in(cx).done += 1;
            }
            let k = self.known_in(cx);
            let count = k.done;
            k.said.clear();
            k.done = 0;
            // What stopped a claim from being read may be known now, but not when nothing else was found out.
            if k.unread.is_empty() || k.unread.len() == count {
                return Ok(());
            }
        }
    }
    fn look_at(&mut self, cx: GenericsId, said: Said) -> Res<()> {
        match said {
            Said::Same(a, b) => self.unite(cx, a, b),
            Said::Conforms {
                ty,
                interface,
                proof,
            } => self.promise(cx, ty, interface, proof),
            Said::Claim {
                claim,
                args,
                proof,
                is_asked,
            } => {
                let Some(c) = self.claim(claim)? else {
                    self.known_in(cx).unread.push(said);
                    return Ok(());
                };
                let subject = self.fill(c.subject, args)?;
                let bound = self.fill(c.bound, args)?;
                if self.terms.has_error(subject) || self.terms.has_error(bound) {
                    return Ok(());
                }
                if !c.equal || !is_asked {
                    let mut owner = self.unopened(cx, subject)?;
                    if owner.is_none() && c.equal {
                        owner = self.unopened(cx, bound)?;
                    }
                    if let Some(owner) = owner {
                        self.about(cx, owner).waiting.push(said);
                        return Ok(());
                    }
                }
                if c.equal {
                    return self.unite(cx, subject, bound);
                }
                let proof = self.terms.add(Term::Proj {
                    witness: proof,
                    req: claim,
                    args: ListId::EMPTY,
                });
                self.promise(cx, subject, bound, proof)
            }
            Said::Changed(name) => {
                self.say_again(cx, name);
                Ok(())
            }
        }
    }
    /// Says once more what is known about a name, for the case that it is no longer the best one.
    fn say_again(&mut self, cx: GenericsId, name: TermId) {
        let old = core::mem::take(self.about(cx, name));
        let said = &mut self.known_in(cx).said;
        let other = old.better.into_iter().chain(old.form);
        said.extend(other.map(|other| Said::Same(name, other)));
        said.extend(old.given.iter().map(|&(interface, proof)| Said::Conforms {
            ty: name,
            interface,
            proof,
        }));
        said.extend(old.waiting);
        said.extend(old.builds.into_iter().map(Said::Changed));
    }
    /// Makes one of two names stand for both.
    fn unite(&mut self, cx: GenericsId, a: TermId, b: TermId) -> Res<()> {
        let count = self.known_in(cx).said.len();
        let names = (self.best_name(cx, a, false)?, self.best_name(cx, b, false)?);
        let said = &mut self.known_in(cx).said;
        if said.len() != count {
            // What interfaces say about the names on the way has just come up, and it can change them.
            said.push(Said::Same(a, b));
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
        let mut parts = List::new();
        self.parts_of(cx, better, &mut parts)?;
        if parts.contains(&worse) {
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
    fn promise(&mut self, cx: GenericsId, ty: TermId, interface: TermId, proof: TermId) -> Res<()> {
        let name = self.best_name(cx, ty, false)?;
        // A type without parameters says by itself to what it conforms.
        if !self.is_open(name) {
            return Ok(());
        }
        self.note_parts(cx, name)?;
        let about = self.about(cx, name);
        about.given.push((interface, proof));
        let is_used = about.is_read || about.opened != Opened::No;
        match is_used {
            true => self.take_promises(cx, name, false),
            false => Ok(()),
        }
    }
    /// Looks at the interfaces to which a type conforms and at all that they inherit from.
    ///
    /// Reading what an interface inherits from can lead here, through some other type. Only those that ask for this type need it then, and for them it is a mistake in the program.
    fn take_promises(&mut self, cx: GenericsId, name: TermId, is_asked: bool) -> Res<()> {
        loop {
            let about = self.about(cx, name);
            let Some(&(interface, proof)) = about.given.get(about.taken) else {
                return Ok(());
            };
            let mut new = List::new();
            if self.find_promise(cx, name, interface)?.is_none() {
                if !is_asked && self.is_being_read(interface) {
                    self.partial_reads += 1;
                    return Ok(());
                }
                for p in self.inherited(interface, name, proof)? {
                    if self.find_promise(cx, name, p.interface)?.is_none() {
                        new.push(p);
                    }
                }
            }
            let about = self.about(cx, name);
            about.taken += 1;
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
        if let Some(p) = same.find(|p| self.same_type(p.interface, interface)) {
            return Ok(Some(p.proof));
        }
        // The arguments of the interface can have other names.
        if known.is_empty() || self.unopened(cx, interface)?.is_some() {
            return Ok(None);
        }
        let wanted = self.best_name(cx, interface, false)?;
        for p in known {
            if self.unopened(cx, p.interface)?.is_none() {
                let own = self.best_name(cx, p.interface, false)?;
                if self.same_type(own, wanted) {
                    return Ok(Some(p.proof));
                }
            }
        }
        Ok(None)
    }
    fn say_claims(&mut self, cx: GenericsId, promises: &[Promise], is_asked: bool) {
        // An interface can build on what the ones that it inherits from say.
        for p in promises.iter().rev() {
            for claim in self.constraints_of(p.scope) {
                self.known_in(cx).said.push(Said::Claim {
                    claim,
                    args: p.args,
                    proof: p.proof,
                    is_asked,
                });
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
            self.promise(cx, name, interface, proof)?;
        }
        Ok(())
    }

    /// The best name for a term as far as is known by now.
    pub(crate) fn best_name(&mut self, cx: GenericsId, t: TermId, is_asked: bool) -> Res<TermId> {
        if !self.is_open(t) || self.is_pack_param(cx, t) {
            return Ok(t);
        }
        let k = self.known_in(cx);
        let version = k.version;
        if let Some(&b) = k.best.get(&t)
            && b.version == version
            && (b.is_asked || !is_asked)
        {
            if b.is_open {
                self.partial_reads += 1;
            }
            return Ok(b.name);
        }
        let mut best = Best {
            name: t,
            version,
            is_asked,
            is_open: true,
        };
        k.best.insert(t, best);
        let r = self.find_best_name(cx, t, is_asked);
        best.is_open = false;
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
        self.open_name(cx, owner, is_asked)?;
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
            self.promise(cx, owner, interface, witness)?;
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
    /// Collects everything that a name is built with and that can have a better name.
    fn parts_of(&mut self, cx: GenericsId, name: TermId, out: &mut List<TermId>) -> Res<()> {
        let term = self.terms.get(name);
        let mut parts: List<TermId> = self.terms.parts(term).collect();
        if let Term::Proj { witness, args, .. } = term {
            parts = List::from(self.terms.list(args));
            if let Some((owner, interface)) = self.proven(cx, witness)? {
                parts.push(self.best_name(cx, owner, false)?);
                parts.extend(self.terms.parts(self.terms.get(interface)));
            }
        }
        for x in parts {
            if self.is_open(x) && !self.is_proof(x) && !out.contains(&x) {
                out.push(x);
                self.parts_of(cx, x, out)?;
            }
        }
        Ok(())
    }
    fn note_parts(&mut self, cx: GenericsId, name: TermId) -> Res<()> {
        if self.about(cx, name).is_noted {
            return Ok(());
        }
        let mut parts = List::new();
        self.parts_of(cx, name, &mut parts)?;
        for x in parts {
            self.about(cx, x).builds.push(name);
        }
        self.about(cx, name).is_noted = true;
        Ok(())
    }
}
