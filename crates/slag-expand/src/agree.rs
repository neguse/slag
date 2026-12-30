//! Lets a program agree on claims when several declarations say that a type conforms to an interface.
//!
//! The first claim that the program comes to counts, so it has to be followed in the order in which upstream puts it together.
//! First everything is linked that the entry points can need. The claims of declarations without parameters are complete then.
//! After that the generic functions get their arguments, and only with them come the claims of extensions for many types.
//! A [`Queue`] has the order of that. What needs only things that were linked early comes before the rest, and what uses a claim comes directly after it.

use crate::Expansion;
use crate::func::MAX_DEPTH;
use slag_base::{List, Map, Set, Shared};
use slag_ir::*;
use slag_sema::{Agreed, GenericsId, Kind, Links, Meaning, Res, World};

/// What is left to do while a program is linked.
enum Step {
    Look(TermId),
    Code(Sym),
    /// Everything is linked that this needs.
    Linked(TermId),
    /// Everything in the term has been looked at.
    Known(TermId),
}

/// What the entry points of a program can need.
#[derive(Default)]
struct Linked {
    /// Whether all is looked at that a claim for many types has. Otherwise it is only what some code asks for.
    is_whole: bool,
    /// The next step stands last.
    todo: List<Step>,
    seen: Set<TermId>,
    /// The terms that each function uses.
    code: Map<Sym, Shared<List<TermId>>>,
    /// Declarations and complete claims in the order in which they were linked. Those with parameters stand here without arguments.
    linked: Set<TermId>,
    /// What gets arguments that are known already, in the order in which it was found.
    known: List<TermId>,
    /// Claims as those see them who make them.
    claims: Map<TermId, Claim>,
    /// The requirements that some code asks for, by the interface.
    asked: Map<Sym, List<Sym>>,
    /// What gets arguments together with a claim, for claims that depend on parameters.
    inside: Map<TermId, Inside>,
}

struct Claim {
    interface: Sym,
    /// What the claim has for the requirements that some code asks for, as far as they have been looked at.
    answers: List<TermId>,
}

/// The parts of a claim for many types.
struct Inside {
    /// The claims for interfaces from which the interface of the claim inherits.
    nested: List<TermId>,
    terms: List<TermId>,
}

/// What a declaration with parameters uses.
///
/// Upstream puts what depends on the parameters in front of the code, and each of it as far to the front as it can.
/// That is directly after the last thing of which it is made.
#[derive(Default)]
struct Block {
    terms: List<TermId>,
    seen: Set<TermId>,
    /// What does not depend on the parameters.
    rest: List<TermId>,
}

/// A term without parameters that a program uses.
struct Item {
    /// This changes when a claim in it turns out to be another one.
    term: TermId,
    /// What has to be there before it.
    parts: List<usize>,
    /// What it is a part of, the oldest first.
    users: List<usize>,
    /// How many functions got arguments before it was found.
    depth: u32,
    /// Whether some code or a claim that counts has it, and not only other terms.
    is_used: bool,
    is_waiting: bool,
    /// Whether it has shown once what it is a part of.
    has_shown: bool,
    is_done: bool,
    /// Another item that it has turned out to be.
    same_as: Option<usize>,
}

/// Everything that gets arguments, and what of it still waits for them. What upstream comes to first stands last.
#[derive(Default)]
struct Queue {
    items: List<Item>,
    /// Also under the names that the terms had before.
    by_term: Map<TermId, usize>,
    todo: List<usize>,
}

impl Expansion {
    /// What the modules of the program leave to each other, and on which claims all of it agrees.
    pub(crate) fn link_program(&mut self, w: &mut World) -> Res<Links> {
        let all = self.modules(w);
        let mut links = w.links_of(&self.program.modules, &all);
        if w.may_disagree() {
            let linked = w.in_program(&mut links, |w| self.link(w))?;
            // Nothing that was found before the program agrees may stay.
            links = w.links_of(&self.program.modules, &all);
            links.agreed = Some(Agreed::default());
            w.in_program(&mut links, |w| linked.agree(w))?;
        }
        Ok(links)
    }
    fn link(&mut self, w: &mut World) -> Res<Linked> {
        // Upstream links whole claims for many types. What nobody asks for goes away later, but the order stays.
        let whole = self.link_with(w, true)?.linked;
        let mut l = self.link_with(w, false)?;
        let mut linked: List<TermId> = l.linked.iter().copied().collect();
        linked.sort_by_key(|t| whole.index_of(t).unwrap_or(whole.len()));
        l.linked = linked.into_iter().collect();
        Ok(l)
    }
    fn link_with(&mut self, w: &mut World, is_whole: bool) -> Res<Linked> {
        let mut l = Linked {
            is_whole,
            ..Linked::default()
        };
        for e in self.program.exports.iter().rev() {
            l.todo.push(Step::Look(e.func));
        }
        for e in self.program.entries.iter().rev() {
            l.todo.push(Step::Look(e.func));
        }
        loop {
            while let Some(step) = l.todo.pop() {
                w.meter.work(1);
                w.meter.check()?;
                match step {
                    Step::Look(t) => l.look(w, t)?,
                    Step::Code(s) => self.link_code(w, &mut l, s)?,
                    Step::Linked(t) => _ = l.linked.insert(t),
                    Step::Known(t) => l.known.push(t),
                }
            }
            // Of what a claim has, only the answers to what the code asks for get into the program.
            l.look_at_answers(w)?;
            if l.todo.is_empty() {
                break;
            }
        }
        for c in self.program.conformances.clone() {
            if let Some(proof) = w.find_proof(GenericsId(0), c.ty, c.interface)? {
                l.known.push(proof);
            }
        }
        if !is_whole {
            l.look_inside_claims(w)?;
        }
        Ok(l)
    }
    fn link_code(&mut self, w: &mut World, l: &mut Linked, s: Sym) -> Res<()> {
        if l.code.contains_key(&s) {
            return Ok(());
        }
        let mut block = Block::default();
        if w.has_function_type(s) {
            let own = w.generics(s)?;
            let own = w.terms.identity(w.generics_table[own].params.len() as u32);
            let ty = w.function_type(s, own)?;
            block.add(w, ty)?;
            block.rest.clear();
        }
        for t in self.terms_in(w, s)? {
            block.add(w, t)?;
        }
        let code = block.order();
        l.todo.extend(code.iter().rev().map(|&t| Step::Look(t)));
        l.code.insert(s, Shared::new(code));
        Ok(())
    }
    /// The functions, types and proofs that the code of a function names, each once.
    fn terms_in(&mut self, w: &mut World, s: Sym) -> Res<List<TermId>> {
        let g = w.generics(s)?;
        let own = w.terms.identity(w.generics_table[g].params.len() as u32);
        if let Some((_, first)) = w.original(s, own)? {
            return Ok(List::from([first]));
        }
        let by = match w.kind(s) {
            Kind::Global if w.decl(s).init.is_none() => return Ok(List::new()),
            Kind::Global => w.start_function(s)?,
            _ => match w.meaning_for(s, own, &self.program.target.has)? {
                None => Some(s),
                Some(Meaning::Body(by) | Meaning::Foreign(by)) => Some(by),
                Some(_) => None,
            },
        };
        let Some(f) = by.map(|by| self.bodies.get(w, by)).transpose()?.flatten() else {
            return Ok(List::new());
        };
        let body = &f.body;
        let mut dead = Set::new();
        let mut seen = Set::new();
        let mut out = List::new();
        for id in body.walk() {
            let i = &body.insts[id];
            // What can never run is gone before upstream links a program.
            if dead.contains(&id) {
                continue;
            }
            if i.op == Op::If
                && let Operand::Const(c) = body.args(id)[0].operand::<TermId>()
                && let Some(c) = w.terms.as_int(c)
            {
                body.walk_from(i.regions.at((c != 0) as usize), |id| {
                    dead.insert(id);
                });
            }
            let results = i.results.iter().map(|r| body.values[r]);
            let named = i.op.names_function() || matches!(i.op, Op::MakeDyn | Op::IsDyn);
            let named = named.then_some(TermId(i.data));
            let args = body.args(id).iter();
            let consts = args.filter_map(|a| match a.operand::<TermId>() {
                Operand::Const(t) => Some(t),
                Operand::Value(_) => None,
            });
            // Upstream makes a value from a constant before the instruction that uses it.
            out.extend(
                consts
                    .chain(results)
                    .chain(named)
                    .filter(|&t| seen.insert(t)),
            );
        }
        Ok(out)
    }
}

impl Linked {
    fn look(&mut self, w: &mut World, t: TermId) -> Res<()> {
        if w.terms.has_error(t) || !self.seen.insert(t) {
            return Ok(());
        }
        let term = w.terms.get(t);
        let (kind, sym, args) = match term {
            Term::Ref { sym, args } => (w.kind(sym), sym, args),
            Term::Proj { req, args, .. } => (w.kind(req), req, args),
            _ => (Kind::Module, Sym::NONE, ListId::EMPTY),
        };
        if matches!(kind, Kind::Base | Kind::Constraint)
            && let Some((inside, interface)) = w.claim_inside(t)?
        {
            let new = || Claim {
                interface,
                answers: List::new(),
            };
            self.claims.get_or_insert_with(inside, new);
            // Upstream knows at once what such a proof means, also when it goes through another interface.
            if w.is_plain_claim(t)? {
                self.linked.insert(t);
                return Ok(());
            }
        }
        if sym.is_none() {
            let parts: List<TermId> = w.terms.parts(term).collect();
            self.todo.extend(parts.into_iter().rev().map(Step::Look));
            return Ok(());
        }
        if !w.terms.has_params(t) && !w.terms.has_opened(t) {
            self.todo.push(Step::Known(t));
        }
        let claim = w.own_claim(t)?;
        let args = claim.map_or(args, |(_, args)| args);
        let args = w.terms.list(args).iter().rev();
        self.todo.extend(args.map(|&t| Step::Look(t)));
        if let Some((claim, _)) = claim {
            self.todo.push(Step::Linked(claim));
            if self.is_whole {
                self.look_inside(w, claim)?;
            }
            return Ok(());
        }
        if let Term::Proj { witness, .. } = term {
            self.ask(w, sym);
            self.todo.push(Step::Look(witness));
            return Ok(());
        }
        self.todo.push(Step::Linked(bare(w, sym)));
        if kind.is_callable() || kind == Kind::Global {
            self.todo.push(Step::Code(sym));
        }
        Ok(())
    }
    /// Looks at all that a claim has.
    fn look_inside(&mut self, w: &mut World, claim: TermId) -> Res<()> {
        let (block, _) = self.block_of(w, claim, true)?;
        let terms = block.order().into_iter().rev();
        self.todo.extend(terms.map(Step::Look));
        Ok(())
    }
    /// Finds out what gets arguments together with each claim.
    fn look_inside_claims(&mut self, w: &mut World) -> Res<()> {
        for i in 0..self.claims.len() {
            let claim = *self.claims.entry_at(i).0;
            let is_whole = w.own_claim(claim)?.is_some_and(|(own, _)| own == claim);
            if is_whole && w.terms.has_params(claim) {
                // What nobody asks for goes away, but the rest stays in its order.
                let (all, _) = self.block_of(w, claim, true)?;
                let (asked, nested) = self.block_of(w, claim, false)?;
                let terms = all.terms.into_iter().filter(|t| asked.seen.contains(t));
                let terms = terms.collect();
                self.inside.insert(claim, Inside { nested, terms });
            }
        }
        Ok(())
    }
    /// What a claim has for all requirements or for those that some code asks for, and the claims that are parts of it.
    fn block_of(&self, w: &mut World, claim: TermId, is_all: bool) -> Res<(Block, List<TermId>)> {
        let mut block = Block::default();
        let mut nested: List<TermId> = List::new();
        let mut seen = Set::new();
        let mut open = List::from([(claim, true)]);
        while let Some((t, is_claim)) = open.pop() {
            w.meter.work(1);
            if !is_claim {
                block.add(w, t)?;
                continue;
            }
            if !seen.insert(t) {
                continue;
            }
            if t != claim {
                nested.push(t);
            }
            let Some((_, interface)) = w.claim_inside(t)? else {
                continue;
            };
            let asked = self.asked.get(&interface);
            let mut answers = List::new();
            for req in requirements(w, interface) {
                if is_all || asked.is_some_and(|a| a.contains(&req)) {
                    let answer = w.stored_answer(t, req)?;
                    answers.push((answer, is_part_of(w, answer, claim)));
                }
            }
            open.extend(answers.into_iter().rev());
        }
        Ok((block, nested))
    }
    fn ask(&mut self, w: &World, req: Sym) {
        let mut interface = w.syms[req].parent;
        // An accessor belongs to a property.
        if w.kind(interface).is_callable() {
            interface = w.syms[interface].parent;
        }
        let asked = self.asked.get_or_insert_with(interface, List::new);
        if !asked.contains(&req) {
            asked.push(req);
        }
    }
    fn look_at_answers(&mut self, w: &mut World) -> Res<()> {
        for i in 0..self.claims.len() {
            let (&proof, claim) = self.claims.entry_at(i);
            let Some(asked) = self.asked.get(&claim.interface) else {
                continue;
            };
            for req in List::from(&asked[claim.answers.len()..]) {
                w.meter.work(1);
                let answer = w.stored_answer(proof, req)?;
                self.claims.value_at_mut(i).answers.push(answer);
                self.todo.push(Step::Look(answer));
            }
        }
        Ok(())
    }
    /// Comes to the claims in the order in which upstream puts the program together.
    fn agree(&self, w: &mut World) -> Res<()> {
        for &t in self.linked.iter() {
            if w.is_plain_claim(t)? {
                w.agreed(t)?;
            }
        }
        let mut q = Queue::default();
        let (mut linked, mut known) = (Set::new(), Set::new());
        for &t in self.linked.iter() {
            let i = q.add(w, t, 0, &mut linked)?;
            q.items[i].is_done = true;
        }
        for &t in &self.known {
            // Two ways to one complete claim are one claim from the start.
            let t = w.with_linked_claims(t)?;
            let i = q.add(w, t, 0, &mut known)?;
            q.items[i].is_used = true;
        }
        q.start(linked.iter());
        q.start(known.iter());
        while let Some(i) = q.todo.pop() {
            w.meter.work(1);
            w.meter.check()?;
            q.items[i].is_waiting = false;
            if !q.is_needed(i) || !q.is_ready(w, i) {
                continue;
            }
            let item = &mut q.items[i];
            item.is_done = true;
            let (t, depth) = (item.term, item.depth + 1);
            // The first claim for a type and an interface counts.
            let counts = match w.is_proof(t) {
                true => w.agreed(t)?,
                false => t,
            };
            let (code, args) = self.contents(w, t)?;
            // Too many functions with more and more arguments are reported later.
            if depth <= MAX_DEPTH {
                let mut inside = Set::new();
                for &c in code {
                    // What has no parameters is known, so its turn has come or will come without this.
                    if w.terms.has_params(c) {
                        let c = w.fill(c, args)?;
                        let c = w.with_linked_claims(c)?;
                        let c = q.add(w, c, depth, &mut inside)?;
                        // What only a claim has that does not count is not needed.
                        q.items[c].is_used |= counts == t;
                    }
                }
                q.start(inside.iter());
            }
            // What uses the term comes before what is in it.
            q.wake(i);
            if counts != t {
                let by = q.add(w, counts, depth, &mut Set::new())?;
                q.items[by].is_done = true;
                q.replace(w, i, by)?;
            }
        }
        Ok(())
    }
    /// What a term has inside that gets the same arguments, and these arguments.
    fn contents(&self, w: &mut World, t: TermId) -> Res<(&[TermId], ListId)> {
        if let Some((claim, _, args)) = w.rooted(t)? {
            let Some(inside) = self.inside.get(&claim) else {
                return Ok((&[], args));
            };
            // All parts are there together with the claim.
            for &part in &inside.nested {
                let part = w.fill(part, args)?;
                w.agreed(part)?;
            }
            return Ok((&inside.terms, args));
        }
        Ok(match w.terms.get(t) {
            Term::Ref { sym, args } if w.kind(sym).is_callable() => {
                (self.code.get(&sym).map_or(&[], |c| c), args)
            }
            _ => (&[], ListId::EMPTY),
        })
    }
}

impl Block {
    /// Adds something that the declaration uses, and before it all of which it is made.
    fn add(&mut self, w: &mut World, t: TermId) -> Res<()> {
        let is_free = |w: &World, t| w.terms.has_params(t) && !w.terms.has_opened(t);
        if !is_free(w, t) && !self.rest.contains(&t) {
            self.rest.push(t);
        }
        let mut open: List<(TermId, Option<List<TermId>>)> = List::from([(t, None)]);
        while let Some((t, made_of)) = open.pop() {
            w.meter.work(1);
            if let Some(made_of) = made_of {
                let places = made_of
                    .iter()
                    .filter_map(|p| self.terms.iter().position(|x| x == p));
                let place = places.max().map_or(0, |i| i + 1);
                self.terms.insert(place, t);
                continue;
            }
            if !w.terms.has_params(t)
                || matches!(w.terms.get(t), Term::Param(_))
                || !self.seen.insert(t)
            {
                continue;
            }
            let made_of = made_of_what(w, t)?;
            let parts = made_of.clone();
            if is_free(w, t) {
                open.push((t, Some(made_of)));
            }
            open.extend(parts.into_iter().rev().map(|p| (p, None)));
        }
        Ok(())
    }
    /// Everything in the order in which upstream has it.
    fn order(self) -> List<TermId> {
        self.terms.into_iter().chain(self.rest).collect()
    }
}

impl Queue {
    /// Adds a term after its parts, and lists all of them.
    fn add(&mut self, w: &mut World, t: TermId, depth: u32, all: &mut Set<usize>) -> Res<usize> {
        let mut open: List<(TermId, Option<List<TermId>>)> = List::from([(t, None)]);
        while let Some((t, made_of)) = open.pop() {
            w.meter.work(1);
            if let Some(&i) = self.by_term.get(&t) {
                all.insert(self.find(i));
                continue;
            }
            let Some(made_of) = made_of else {
                let parts = parts(w, t)?;
                open.push((t, Some(parts.clone())));
                open.extend(parts.into_iter().rev().map(|p| (p, None)));
                continue;
            };
            // The parts can have turned out to be something else before.
            let now = self.with_current_parts(w, t)?;
            if now != t
                && let Some(&i) = self.by_term.get(&now)
            {
                self.by_term.insert(t, i);
                all.insert(self.find(i));
                continue;
            }
            let i = self.items.len();
            let parts = made_of.iter().map(|p| self.find(self.by_term[p]));
            let parts: List<usize> = parts.collect();
            for &p in &parts {
                if self.items[p].users.last() != Some(&i) {
                    self.items[p].users.push(i);
                }
            }
            self.items.push(Item {
                term: now,
                is_done: parts.is_empty(),
                parts,
                users: List::new(),
                depth,
                is_used: false,
                is_waiting: false,
                has_shown: false,
                same_as: None,
            });
            self.by_term.insert(t, i);
            self.by_term.insert(now, i);
            all.insert(i);
        }
        Ok(self.find(self.by_term[&t]))
    }
    /// The item that this one has turned out to be.
    fn find(&self, mut i: usize) -> usize {
        while let Some(next) = self.items[i].same_as {
            i = next;
        }
        i
    }
    /// The term with what its parts have turned out to be.
    fn with_current_parts(&self, w: &mut World, t: TermId) -> Res<TermId> {
        let now = |x: TermId| match self.by_term.get(&x) {
            Some(&i) => self.items[self.find(i)].term,
            None => x,
        };
        if let Some((_, args)) = w.own_claim(t)? {
            let new: List<TermId> = w.terms.list(args).iter().map(|&x| now(x)).collect();
            return Ok(match new[..] == *w.terms.list(args) {
                true => t,
                false => {
                    let args = w.terms.add_list(&new);
                    w.claim_with(t, args)
                }
            });
        }
        Ok(w.terms.rebuild(t, &mut |_, x, _| now(x)))
    }
    /// Puts another item in the place of one, also in everything that it is a part of.
    ///
    /// What is the same after that becomes one item, and it keeps the turn of the item that was there before.
    fn replace(&mut self, w: &mut World, old: usize, by: usize) -> Res<()> {
        self.items[old].same_as = Some(by);
        let mut changed = List::from([old]);
        while let Some(i) = changed.pop() {
            let now = self.find(i);
            let users = match now == i {
                true => self.items[i].users.clone(),
                false => {
                    let users = core::mem::take(&mut self.items[i].users);
                    self.items[now].users.extend(users.iter().copied());
                    users
                }
            };
            for u in users {
                w.meter.work(1);
                if self.items[u].same_as.is_some() {
                    continue;
                }
                let before = self.items[u].term;
                let term = self.with_current_parts(w, before)?;
                if term == before {
                    continue;
                }
                match self.by_term.get(&term).map(|&v| self.find(v)) {
                    Some(v) if v != u => self.items[u].same_as = Some(v),
                    _ => {
                        self.by_term.insert(term, u);
                        self.items[u].term = term;
                    }
                }
                changed.push(u);
            }
        }
        Ok(())
    }
    /// Lets these items come next in this order, and what they are a part of before them.
    fn start<'a>(&mut self, items: impl DoubleEndedIterator<Item = &'a usize>) {
        for &i in items.rev() {
            self.push(i);
            if !core::mem::replace(&mut self.items[i].has_shown, true) {
                self.show(i, false);
            }
        }
    }
    /// Lets everything come next that an item is a part of, because it may be ready now.
    fn wake(&mut self, i: usize) {
        self.items[i].has_shown = true;
        self.show(i, true);
    }
    /// Puts everything on the list that an item is a part of.
    ///
    /// After a change this goes on from all that was not waiting, and otherwise from all that has not been here.
    fn show(&mut self, i: usize, has_changed: bool) {
        let mut open = List::from([i]);
        while let Some(i) = open.pop() {
            for k in (0..self.items[i].users.len()).rev() {
                let user = self.items[i].users[k];
                let was_waiting = !self.push(user);
                if has_changed && was_waiting {
                    continue;
                }
                let is_new = !core::mem::replace(&mut self.items[user].has_shown, true);
                if is_new || has_changed {
                    open.push(user);
                }
            }
        }
    }
    /// Says whether the item was not waiting before.
    fn push(&mut self, i: usize) -> bool {
        let is_new = !core::mem::replace(&mut self.items[i].is_waiting, true);
        if is_new {
            self.todo.push(i);
        }
        is_new
    }
    /// Whether an item still has to get its arguments.
    fn is_needed(&self, i: usize) -> bool {
        let item = &self.items[i];
        let is_open = !item.is_done && item.same_as.is_none();
        is_open && (item.is_used || !item.users.is_empty())
    }
    /// Whether all parts of an item have their arguments.
    fn is_ready(&self, w: &World, i: usize) -> bool {
        let mut open = self.items[i].parts.clone();
        let mut seen = Set::new();
        while let Some(i) = open.pop() {
            let i = self.find(i);
            let item = &self.items[i];
            if item.is_done || !seen.insert(i) {
                continue;
            }
            // Only declarations get arguments, and not the types of the library.
            let is_copied = match w.terms.get(item.term) {
                Term::Ref { sym, .. } => !w.magic.contains_key(&sym),
                Term::Proj { .. } => true,
                _ => false,
            };
            if is_copied {
                return false;
            }
            open.extend(item.parts.iter().copied());
        }
        true
    }
}

/// What a claim for this interface needs an answer to, in the order in which upstream finds the answers.
fn requirements(w: &World, interface: Sym) -> List<Sym> {
    let (mut types, mut claims, mut of_types, mut members) =
        (List::new(), List::new(), List::new(), List::new());
    for &s in w.children_of(interface) {
        match w.kind(s) {
            Kind::Property | Kind::Subscript => members.extend(w.accessors(s)),
            Kind::Assoc => {
                types.push(s);
                let children = w.children_of(s).iter().copied();
                of_types.extend(children.filter(|&c| w.kind(c) == Kind::Base));
            }
            Kind::Base => claims.push(s),
            k if k.is_callable() => members.push(s),
            _ => {}
        }
    }
    let first = types.into_iter().chain(claims);
    first.chain(of_types).chain(members).collect()
}

/// Whether a claim is the part of another one, because the interface of that one inherits from its interface.
fn is_part_of(w: &World, claim: TermId, whole: TermId) -> bool {
    let by = |mut t: TermId| {
        while let Term::Proj { witness, .. } = w.terms.get(t) {
            t = witness;
        }
        t
    };
    match w.terms.get(claim) {
        Term::Proj { req, .. } => {
            matches!(w.kind(req), Kind::Base)
                && matches!((w.terms.get(by(claim)), w.terms.get(by(whole))),
                (Term::Ref { sym: a, .. }, Term::Ref { sym: b, .. }) if a == b)
        }
        _ => false,
    }
}

/// What has to be there before upstream can write down a term.
fn made_of_what(w: &mut World, t: TermId) -> Res<List<TermId>> {
    if let Some((_, args)) = w.own_claim(t)? {
        return Ok(List::from(w.terms.list(args)));
    }
    let term = w.terms.get(t);
    let Term::Ref { sym, args } = term else {
        return Ok(w.terms.parts(term).collect());
    };
    let mut parts = List::from(w.terms.list(args));
    if w.has_function_type(sym) {
        parts.push(w.function_type(sym, args)?);
    }
    Ok(parts)
}

/// The declaration itself, without arguments.
fn bare(w: &mut World, sym: Sym) -> TermId {
    let args = ListId::EMPTY;
    w.terms.add(Term::Ref { sym, args })
}

/// What has to be there before a term. Nothing has to be there before a declaration or a complete claim.
fn parts(w: &mut World, t: TermId) -> Res<List<TermId>> {
    if w.terms.has_params(t) || w.is_plain_claim(t)? {
        return Ok(List::new());
    }
    if let Some((claim, args)) = w.own_claim(t)? {
        let args = w.terms.list(args).iter().copied();
        return Ok([claim].into_iter().chain(args).collect());
    }
    let term = w.terms.get(t);
    let Term::Ref { sym, args } = term else {
        return Ok(w.terms.parts(term).collect());
    };
    if args == ListId::EMPTY {
        return Ok(List::new());
    }
    // Upstream drops the parameters of a struct that its fields do not depend on.
    let used = w.used_args(sym)?;
    let is_used = |i: &usize| used.as_ref().is_none_or(|u| u[*i]);
    let args = List::from(w.terms.list(args));
    let args = (0..args.len()).filter(is_used).map(|i| args[i]);
    Ok([bare(w, sym)].into_iter().chain(args).collect())
}
