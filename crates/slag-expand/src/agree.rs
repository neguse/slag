//! Lets a program agree on claims when several declarations say that a type conforms to an interface.
//!
//! The first claim that the program comes to counts, so it has to be followed in the order in which upstream puts it together.
//! First everything is linked that the entry points can need. The claims of declarations without parameters are complete then.
//! A module knows only that the claims of others exist, so what it needs of them is looked up next.
//! After that the generic functions get their arguments, and only with them come the claims of extensions for many types.
//! A [`Queue`] has the order of that. What needs only things that were linked early comes before the rest, and what uses a claim comes directly after it.

use crate::Expansion;
use crate::func::MAX_DEPTH;
use slag_base::{List, Map, Set, Shared};
use slag_ir::*;
use slag_sema::{Agreed, GenericsId, Kind, Links, Meaning, ModuleId, ParamKind, Res, World};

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
    /// Whether every module knows what is in the claims of the others, and no type has arguments that it does not need. Otherwise it still has to look that up.
    knows_claims: bool,
    /// Whether some type has arguments that it does not need.
    drops_args: bool,
    /// The next step stands last.
    todo: List<Step>,
    seen: Set<TermId>,
    /// The terms that each function uses.
    code: Map<Sym, Shared<List<TermId>>>,
    /// The terms that each element has for itself, for each `expand` in a function.
    repeated: Map<(Sym, u32), Shared<List<TermId>>>,
    /// Declarations and complete claims in the order in which they were linked. Those with parameters stand here without arguments.
    linked: Set<TermId>,
    /// What gets arguments that are known already, in the order in which it was found.
    known: List<TermId>,
    /// What of this is left when all has been looked up.
    left: Option<List<TermId>>,
    /// Claims as those see them who make them.
    claims: Map<TermId, Claim>,
    /// The requirements that some code asks for.
    asked: Set<Sym>,
    /// What claims for an interface need answers to.
    requirements: Map<Sym, Shared<List<Sym>>>,
    /// What gets arguments together with a claim, for claims that depend on parameters.
    inside: Map<TermId, Inside>,
    /// Terms as the code of each module has them.
    seen_from: Map<(ModuleId, TermId), TermId>,
    /// Terms as code with parameters has them.
    with_lookups: Map<TermId, TermId>,
    /// Terms without ways through claims.
    without_ways: Map<TermId, TermId>,
}

struct Claim {
    interface: Sym,
    /// The requirements that some code asks for, as far as what the claim has for them has been looked at.
    answered: Set<Sym>,
}

/// The parts of a claim for many types.
struct Inside {
    /// The claims for interfaces from which the interface of the claim inherits.
    nested: List<TermId>,
    terms: List<TermId>,
}

/// What a function uses.
struct Uses {
    /// This is in the order of the code, also with what is repeated.
    terms: List<TermId>,
    repeats: List<Repeat>,
}

/// An `expand` in the code of a function.
struct Repeat {
    /// The type of its result.
    ty: TermId,
    /// The terms in it.
    terms: List<TermId>,
}

/// What a declaration with parameters uses, or what an `expand` repeats.
///
/// Upstream puts what depends on the parameters in front of the code, and each of it as far to the front as it can.
/// That is directly after the last thing of which it is made.
struct Block {
    /// The parameters of the declaration.
    cx: GenericsId,
    terms: List<Part>,
    seen: Set<TermId>,
    /// The keys of what is still there when types have lost the arguments that they do not need.
    left: Set<TermId>,
    /// What does not depend on the parameters, or only means something inside of an `expand`.
    rest: Set<TermId>,
    /// Whether this is what an `expand` repeats, so that only what depends on the element belongs to it.
    is_repeated: bool,
}

/// A term that depends on the parameters of what uses it.
struct Part {
    key: TermId,
    term: TermId,
    /// The keys of what it is made of.
    made_of: List<TermId>,
    /// Whether it stands where the code has it, and not as far to the front as it can.
    is_fixed: bool,
    /// Whether it means something only inside of an `expand`.
    is_repeated: bool,
    /// Whether it stands outside of the `expand` that uses it here.
    is_outside: bool,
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
    /// Which one of all items that have turned out to be this one has their turn.
    turn: usize,
}

/// What stands in a term for something that is only found when its turn comes.
///
/// It is no [`Term`] of its own, because the checker knows all of this at once.
enum Awaited {
    /// What a claim has for a requirement, with the own arguments of the requirement.
    Answer(TermId, Sym, List<TermId>),
    /// One element of a pack, by its number. The last number is that of the item that repeats something for it, because each of them finds its elements for itself.
    Element(TermId, u32, u32),
    /// All that an `expand` repeats for the elements of a pack. It says which one of a function, and has the arguments of the function.
    Repeat(TermId, (Sym, u32), List<TermId>),
}

/// Everything that gets arguments, and what of it still waits for them. What upstream comes to first stands last.
#[derive(Default)]
struct Queue {
    items: List<Item>,
    /// The items by the keys of their terms, also of those that they had before.
    by_key: Map<TermId, usize>,
    todo: List<usize>,
}

impl Expansion {
    /// What the modules of the program leave to each other, and on which claims all of it agrees.
    pub(crate) fn link_program(&mut self, w: &mut World) -> Res<Links> {
        let all = self.modules(w);
        let mut links = w.links_of(&self.program.modules, &all);
        if w.may_disagree(&all) {
            links.agreed = Some(Agreed::default());
            let mut linked = w.in_program(&mut links, |w| self.link(w))?;
            w.in_program(&mut links, |w| linked.agree(w))?;
            let agreed = links.agreed.take();
            // Nothing that was found before the program agrees may stay.
            links = w.links_of(&self.program.modules, &all);
            links.agreed = agreed.map(Agreed::settled);
        }
        Ok(links)
    }
    fn link(&mut self, w: &mut World) -> Res<Linked> {
        // Upstream links whole claims for many types. What nobody asks for goes away later, but the order stays, and so does what complete claims have for it.
        let whole = Linked {
            is_whole: true,
            ..Linked::default()
        };
        let whole = self.link_with(w, whole)?;
        let l = Linked {
            asked: whole.asked,
            ..Linked::default()
        };
        let (whole, mut l) = (whole.linked, self.link_with(w, l)?);
        let mut linked: List<TermId> = l.linked.iter().copied().collect();
        if l.drops_args || l.known.iter().any(|&t| as_lookup(w, t).is_some()) {
            // A claim goes away before any function gets arguments when only something was looked up in it, or when only a type has it that does not need it.
            let left = Linked {
                knows_claims: true,
                asked: l.asked.clone(),
                ..Linked::default()
            };
            let left = self.link_with(w, left)?;
            linked.retain(|t| left.linked.contains(t));
            l.left = Some(left.known);
        }
        linked.sort_by_key(|t| whole.index_of(t).unwrap_or(whole.len()));
        l.linked = linked.into_iter().collect();
        Ok(l)
    }
    fn link_with(&mut self, w: &mut World, mut l: Linked) -> Res<Linked> {
        for e in self.program.exports.iter().rev() {
            l.todo.push(Step::Look(e.func));
        }
        for e in self.program.entries.iter().rev() {
            l.todo.push(Step::Look(e.func));
        }
        self.follow(w, &mut l)?;
        // Of what a claim has, only the answers to what the code asks for get into the program.
        loop {
            let asked = l.asked.len();
            let mut i = 0;
            while i < l.claims.len() {
                w.meter.work(1);
                let (&proof, claim) = l.claims.entry_at(i);
                for &req in l.requirements(w, claim.interface).iter() {
                    let is_new = |l: &mut Linked| l.claims.value_at_mut(i).answered.insert(req);
                    if l.asked.contains(&req) && is_new(&mut l) {
                        let answer = l.answer(w, proof, req)?;
                        l.todo.push(Step::Look(answer));
                        self.follow(w, &mut l)?;
                    }
                }
                i += 1;
            }
            w.meter.check()?;
            // What came up on the way can also be a question to claims that were looked at before.
            if l.asked.len() == asked {
                break;
            }
        }
        for c in self.program.conformances.clone() {
            if let Some(proof) = w.find_proof(GenericsId(0), c.ty, c.interface)? {
                l.known.push(proof);
            }
        }
        if !l.is_whole {
            l.look_inside_claims(w)?;
        }
        Ok(l)
    }
    /// Takes all steps that are left.
    fn follow(&mut self, w: &mut World, l: &mut Linked) -> Res<()> {
        while let Some(step) = l.todo.pop() {
            w.meter.work(1);
            w.meter.check()?;
            match step {
                Step::Look(t) => l.look(w, t)?,
                Step::Code(s) => self.link_code(w, l, s)?,
                Step::Linked(t) => _ = l.linked.insert(t),
                Step::Known(t) => l.known.push(t),
            }
        }
        Ok(())
    }
    fn link_code(&mut self, w: &mut World, l: &mut Linked, s: Sym) -> Res<()> {
        if l.code.contains_key(&s) {
            return Ok(());
        }
        let (cx, m) = (w.generics(s)?, w.module_of(s));
        let mut block = Block::new(cx);
        if w.has_function_type(s) {
            let own = w.terms.identity(w.generics_table[cx].params.len() as u32);
            let ty = w.function_type(s, own)?;
            let ty = l.seen_from(w, m, ty)?;
            block.add(w, ty)?;
            block.rest.clear();
        }
        let uses = self.terms_in(w, s)?;
        for t in uses.terms {
            let t = l.seen_from(w, m, t)?;
            block.add(w, t)?;
        }
        let mut seen = match l.knows_claims {
            true => block.in_code(&block.left),
            false => block.in_code(&block.seen),
        };
        let (mut repeated, mut around) = (List::new(), Map::new());
        for repeat in uses.repeats {
            let ty = l.seen_from(w, m, repeat.ty)?;
            let mut block = Block::new(cx);
            block.is_repeated = true;
            for t in repeat.terms {
                let t = l.seen_from(w, m, t)?;
                block.add(w, t)?;
            }
            for &t in block.rest.iter().filter(|&&t| w.terms.has_each(t)) {
                around.get_or_insert_with(t, || repeated.len());
            }
            repeated.push((ty, block));
        }
        let mut is_there = Set::new();
        for &t in block.rest.iter() {
            // What is repeated has an order of its own, and all of it is there as soon as the first of it is.
            if let Some(&k) = around.get(&t)
                && is_there.insert(k)
            {
                let (_, block) = &repeated[k];
                seen.extend(block.terms.iter().map(|p| p.term));
            }
            seen.push(t);
        }
        l.todo.extend(seen.into_iter().rev().map(Step::Look));
        // An `expand` has its turn directly before its type. When that one has no parameters, it comes before all that has.
        let (mut code, mut repeats) = (List::new(), Map::new());
        for (k, (ty, block)) in repeated.into_iter().enumerate() {
            let terms = block.order(&block.seen);
            let terms = terms.into_iter().map(|t| l.with_lookups(w, t)).collect();
            let key = (s, k as u32);
            l.repeated.insert(key, Shared::new(terms));
            let packs = block.terms.iter().filter(|p| !w.is_proof(p.term));
            let mut packs = packs.filter_map(|p| match w.terms.get(p.term) {
                Term::Each { pack, .. } => Some(pack),
                _ => None,
            });
            let over = match w.terms.get(ty) {
                Term::Expand { over, .. } => over,
                _ => packs.next().unwrap_or(ty),
            };
            let own = w.terms.identity(w.generics_table[cx].params.len() as u32);
            let own = List::from(w.terms.list(own));
            let t = Awaited::Repeat(over, key, own).term(&mut w.terms);
            match w.terms.has_params(ty) {
                true => {
                    let ty = w.linked_key(ty)?;
                    repeats.get_or_insert_with(ty, List::new).push(t);
                }
                false => code.push(t),
            }
        }
        if cx == GenericsId(0) {
            l.known.extend(core::mem::take(&mut code));
        }
        for t in block.order(&block.left) {
            let own: Option<&List<TermId>> = repeats.get(&w.linked_key(t)?);
            code.extend(own.iter().flat_map(|own| own.iter().copied()));
            code.push(l.with_lookups(w, t));
        }
        l.code.insert(s, Shared::new(code));
        Ok(())
    }
    /// The functions, types and proofs that the code of a function names, each once.
    fn terms_in(&mut self, w: &mut World, s: Sym) -> Res<Uses> {
        let g = w.generics(s)?;
        let own = w.terms.identity(w.generics_table[g].params.len() as u32);
        let only = |terms| Uses {
            terms,
            repeats: List::new(),
        };
        if w.kind(s) == Kind::Struct {
            return Ok(only(field_types(w, s)?));
        }
        if let Some((_, first)) = w.original(s, own)? {
            return Ok(only(List::from([first])));
        }
        let by = match w.kind(s) {
            Kind::Global if w.decl(s).init.is_none() => return Ok(only(List::new())),
            Kind::Global => w.start_function(s)?,
            _ => match w.meaning_for(s, own, &self.program.target.has)? {
                None => Some(s),
                Some(Meaning::Body(by) | Meaning::Foreign(by)) => Some(by),
                Some(_) => None,
            },
        };
        let Some(f) = by.map(|by| self.bodies.get(w, by)).transpose()?.flatten() else {
            return Ok(only(List::new()));
        };
        let body = &f.body;
        let calls = calls_around(body);
        let of_elements = OfElements::new(w, g, body)?;
        let mut dead = Set::new();
        let mut seen = Set::new();
        let mut out = List::new();
        let mut repeats: List<Repeat> = List::new();
        // The innermost `expand` around each instruction.
        let mut repeated: Map<InstId, usize> = Map::new();
        for id in body.walk() {
            // What can never run is gone before upstream links a program.
            if dead.contains(&id) {
                continue;
            }
            // Upstream makes the types of a call before it comes to the arguments.
            for &call in calls.get(&id).iter().flat_map(|c| c.iter().rev()) {
                let i = &body.insts[call];
                let mut types: List<TermId> =
                    i.results.iter().map(|r| of_elements.ty(body, r)).collect();
                if i.op.names_function() {
                    types.extend(type_of_function(w, g, of_elements.function(body, call))?);
                }
                // What does not depend on parameters is linked when the call itself is.
                out.extend(types.into_iter().filter(|&t| w.terms.has_params(t)));
            }
            let i = &body.insts[id];
            if i.op == Op::If
                && let Operand::Const(c) = body.args(id)[0].operand::<TermId>()
                && let Some(c) = w.terms.as_int(c)
            {
                body.walk_from(i.regions.at((c != 0) as usize), |id| {
                    dead.insert(id);
                });
            }
            let results = i.results.iter().map(|r| of_elements.ty(body, r));
            let results: List<TermId> = results.collect();
            let named = i.op.names_function() || matches!(i.op, Op::MakeDyn | Op::IsDyn);
            let named = named.then_some(of_elements.function(body, id));
            let fields = match (i.op, results.first()) {
                (Op::Make, Some(&ty)) => fields_of_type(w, ty)?,
                _ => List::new(),
            };
            // Upstream makes a value from a constant before the instruction that uses it.
            let mut terms = List::new();
            for (at, a) in body.args(id).iter().enumerate() {
                if let Operand::Const(t) = a.operand::<TermId>() {
                    let value = Value::of_field(w, fields.get(at), t);
                    terms.extend(makers(w, value)?);
                }
            }
            terms.extend(results.iter().copied().chain(named));
            if !fields.is_empty() {
                terms.push(made_value(w, results[0]));
            }
            if let Some(&n) = repeated.get(&id) {
                repeats[n].terms.extend(terms.iter().copied());
            }
            out.extend(terms.into_iter().filter(|&t| seen.insert(t)));
            if i.op == Op::Expand {
                body.walk_from(i.regions.at(0), |id| {
                    repeated.insert(id, repeats.len());
                });
                repeats.push(Repeat {
                    ty: results[0],
                    terms: List::new(),
                });
            }
        }
        Ok(Uses {
            terms: out,
            repeats,
        })
    }
}

impl Linked {
    fn look(&mut self, w: &mut World, t: TermId) -> Res<()> {
        if w.terms.has_error(t) || !self.seen.insert(t) {
            return Ok(());
        }
        if let Some((claim, req, own)) = as_lookup(w, t) {
            self.asked.insert(req);
            self.todo.push(Step::Known(t));
            self.todo.extend(own.into_iter().rev().map(Step::Look));
            self.todo.push(Step::Look(claim));
            return Ok(());
        }
        let term = w.terms.get(t);
        let (kind, sym, args) = match term {
            Term::Ref { sym, args } => (w.kind(sym), sym, args),
            Term::Proj { req, args, .. } => (w.kind(req), req, args),
            _ => (Kind::Module, Sym::NONE, ListId::EMPTY),
        };
        if let Term::Composite { .. } = term {
            let parts = left_of(w, GenericsId(0), t)?.into_iter().rev();
            self.todo.extend(parts.map(Step::Look));
            return Ok(());
        }
        if matches!(kind, Kind::Base | Kind::Constraint)
            && let Some((inside, interface)) = w.claim_inside(t)?
        {
            let new = || Claim {
                interface,
                answered: Set::new(),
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
        if !w.terms.has_params(t) && !w.terms.has_opened(t) && !w.terms.has_each(t) {
            self.todo.push(Step::Known(t));
        }
        let claim = w.own_claim(t)?;
        let args = match claim {
            Some((_, args)) => List::from(w.terms.list(args)),
            None => {
                let (all, used) = (List::from(w.terms.list(args)), used_args(w, sym, args)?);
                self.drops_args |= used.len() < all.len();
                match self.knows_claims {
                    true => used,
                    false => all,
                }
            }
        };
        self.todo.extend(args.into_iter().rev().map(Step::Look));
        if let Some((claim, _)) = claim {
            self.todo.push(Step::Linked(claim));
            if self.is_whole {
                self.look_inside(w, claim)?;
            }
            return Ok(());
        }
        if let Term::Proj { witness, .. } = term {
            self.asked.insert(sym);
            self.todo.push(Step::Look(witness));
            return Ok(());
        }
        self.todo.push(Step::Linked(bare(w, sym)));
        if kind.is_callable() || kind == Kind::Global || is_struct(w, sym) {
            self.todo.push(Step::Code(sym));
        }
        Ok(())
    }
    /// The term as the code of this module has it.
    ///
    /// Of a claim that another module makes, the code knows only that it exists. It has to look up what follows from the claim.
    fn seen_from(&mut self, w: &mut World, m: ModuleId, t: TermId) -> Res<TermId> {
        let t = self.without_ways(w, t)?;
        match self.knows_claims {
            true => Ok(t),
            false => self.with_strange_claims(w, m, t),
        }
    }
    /// The term with what the code of this module looks up in the claims of other modules.
    ///
    /// It follows no ways through claims: where they form a circle, a term is a part of what its own way leads to.
    fn with_strange_claims(&mut self, w: &mut World, m: ModuleId, t: TermId) -> Res<TermId> {
        if let Some(&known) = self.seen_from.get(&(m, t)) {
            return Ok(known);
        }
        w.meter.work(1);
        let term = w.terms.get(t);
        let new = match w.rooted(t)? {
            Some((_, owner, args)) if args == ListId::EMPTY => match term {
                Term::Proj { witness, req, args }
                    if w.module_of(owner) != m
                        && args == ListId::EMPTY
                        && w.own_claim(t)?.is_none() =>
                {
                    let claim = self.with_strange_claims(w, m, witness)?;
                    looked_up(w, claim, req, &[])
                }
                _ => t,
            },
            _ => {
                let parts: List<TermId> = w.terms.parts(term).collect();
                let mut new = List::new();
                for &p in &parts {
                    new.push(self.with_strange_claims(w, m, p)?);
                }
                match new == parts {
                    true => t,
                    false => {
                        let mut new = new.into_iter();
                        w.terms.rebuild(t, &mut |_, x, _| new.next().unwrap_or(x))
                    }
                }
            }
        };
        self.seen_from.insert((m, t), new);
        Ok(new)
    }
    /// The term without ways that lead through one claim to another one. Upstream's checker already finds out where they lead.
    ///
    /// What the claim itself says stays a part of it, which code has to look up.
    fn without_ways(&mut self, w: &mut World, t: TermId) -> Res<TermId> {
        if let Some(&known) = self.without_ways.get(&t) {
            return Ok(known);
        }
        // Claims can lead to each other in a circle, and there the way ends.
        self.without_ways.insert(t, t);
        w.meter.work(1);
        let term = w.terms.get(t);
        let parts: List<TermId> = w.terms.parts(term).collect();
        let mut new = List::new();
        for &p in &parts {
            new.push(self.without_ways(w, p)?);
        }
        let mut end = match new == parts {
            true => t,
            false => {
                let mut new = new.into_iter();
                w.terms.rebuild(t, &mut |_, x, _| new.next().unwrap_or(x))
            }
        };
        if let Term::Proj { witness, req, .. } = w.terms.get(end)
            && w.kind(req) == Kind::Base
            && w.own_claim(end)?.is_none()
            && let Some((claim, by, args)) = w.rooted(witness)?
        {
            let answer = w.stored_answer(claim, req)?;
            let answer = w.norm(answer)?;
            let is_part = w.rooted(answer)?.is_some_and(|(_, also, _)| also == by);
            if !is_part && !w.terms.has_error(answer) {
                let answer = w.fill(answer, args)?;
                end = self.without_ways(w, answer)?;
            }
        }
        self.without_ways.insert(t, end);
        Ok(end)
    }
    /// The term as code has it that gets its claims from its caller, and has to look up what follows from them.
    ///
    /// The answers come one after the other when the code gets its arguments, and until then what depends on them cannot have its turn.
    fn with_lookups(&mut self, w: &mut World, t: TermId) -> TermId {
        if !w.terms.has_params(t) && !w.terms.has_each(t) {
            return t;
        }
        if let Some(&known) = self.with_lookups.get(&t) {
            return known;
        }
        w.meter.work(1);
        let term = w.terms.get(t);
        let parts: List<TermId> = w.terms.parts(term).collect();
        let new: List<TermId> = parts.iter().map(|&p| self.with_lookups(w, p)).collect();
        let is_open = |w: &World, t| match w.terms.get(t) {
            Term::Each { .. } => true,
            _ => is_param(w, t) || as_lookup(w, t).is_some(),
        };
        let new = match term {
            Term::Proj { req, .. } if is_open(w, new[0]) && !is_param(w, t) => {
                looked_up(w, new[0], req, &new[1..])
            }
            _ if new == parts => t,
            _ => {
                let mut new = new.into_iter();
                w.terms.rebuild(t, &mut |_, x, _| new.next().unwrap_or(x))
            }
        };
        self.with_lookups.insert(t, new);
        new
    }
    /// What a claim has for a requirement, as the module has it that makes the claim.
    fn answer(&mut self, w: &mut World, claim: TermId, req: Sym) -> Res<TermId> {
        let answer = w.stored_answer(claim, req)?;
        // The claim can stand in its own answer, which was found before the rest of the claim was known.
        let answer = w.norm(answer)?;
        match w.rooted(claim)? {
            Some((_, owner, _)) => self.seen_from(w, w.module_of(owner), answer),
            None => Ok(answer),
        }
    }
    /// Looks at all that a claim has.
    fn look_inside(&mut self, w: &mut World, claim: TermId) -> Res<()> {
        let (block, _) = self.block_of(w, claim, true)?;
        let mut terms = block.in_code(&block.seen);
        terms.extend(block.rest.iter().copied());
        self.todo.extend(terms.into_iter().rev().map(Step::Look));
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
                let terms = all.order(&asked.left).into_iter();
                let terms = terms.map(|t| self.with_lookups(w, t)).collect();
                self.inside.insert(claim, Inside { nested, terms });
            }
        }
        Ok(())
    }
    /// What a claim has for all requirements or for those that some code asks for, and the claims that are parts of it.
    fn block_of(
        &mut self,
        w: &mut World,
        claim: TermId,
        is_all: bool,
    ) -> Res<(Block, List<TermId>)> {
        let cx = match w.rooted(claim)? {
            Some((_, owner, _)) => w.generics(owner)?,
            None => GenericsId(0),
        };
        let mut block = Block::new(cx);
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
            let mut answers = List::new();
            for &req in self.requirements(w, interface).iter() {
                if is_all || self.asked.contains(&req) {
                    let answer = self.answer(w, t, req)?;
                    // Another way to a part of the claim is something that upstream looks up in the claim, like anything else that it uses.
                    let is_part = matches!(w.terms.get(answer),
                        Term::Proj { witness, req: by, .. } if (witness, by) == (t, req));
                    answers.push((answer, is_part));
                }
            }
            open.extend(answers.into_iter().rev());
        }
        Ok((block, nested))
    }
    fn requirements(&mut self, w: &World, interface: Sym) -> Shared<List<Sym>> {
        let new = || Shared::new(requirements(w, interface));
        self.requirements.get_or_insert_with(interface, new).clone()
    }
    /// What stands in a claim for a requirement and its own arguments.
    fn found(&mut self, w: &mut World, claim: TermId, req: Sym, own: &[TermId]) -> Res<TermId> {
        let found = match w.rooted(claim)? {
            Some((inside, by, args)) if args == ListId::EMPTY || w.is_general(by) => {
                let answer = self.answer(w, inside, req)?;
                match w.rooted(answer)? {
                    // It is a part of the claim.
                    Some((_, also, _)) if also == by => w.claim_with(answer, args),
                    _ => {
                        let answer = self.with_lookups(w, answer);
                        let mut all = List::from(w.terms.list(args));
                        all.extend_from_slice(own);
                        let all = w.terms.add_list(&all);
                        w.fill(answer, all)?
                    }
                }
            }
            _ => {
                let args = w.terms.add_list(own);
                let t = w.terms.add(Term::Proj {
                    witness: claim,
                    req,
                    args,
                });
                w.norm(t)?
            }
        };
        w.with_linked_claims(found)
    }
    /// Comes to the claims in the order in which upstream puts the program together.
    fn agree(&mut self, w: &mut World) -> Res<()> {
        w.start_to_agree();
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
        // What modules look up in the claims of others is found before any function gets arguments. What was written down last comes first.
        let mut lookups: List<usize> = known.iter().rev().copied().collect();
        loop {
            let (mut later, count) = (List::new(), lookups.len());
            for i in lookups {
                let Some((claim, req, own)) = as_lookup(w, q.items[i].term) else {
                    continue;
                };
                if !w.is_plain_claim(claim)? {
                    later.push(i);
                    continue;
                }
                let found = self.found(w, claim, req, &own)?;
                let by = q.add(w, found, 0, &mut known)?;
                q.replace(w, i, by)?;
            }
            if later.len() == count {
                break;
            }
            lookups = later;
        }
        // Nothing waits for the arguments that a type does not need, but the lookups in them are over, too.
        for i in 0..q.items.len() {
            q.items[i].term = q.with_current_parts(w, q.items[i].term)?;
        }
        if let Some(left) = &self.left {
            let mut all = Set::new();
            for &t in left {
                let t = w.with_linked_claims(t)?;
                q.add(w, t, 0, &mut all)?;
            }
            q.keep(&all);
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
            let i = q.find(i);
            let item = &mut q.items[i];
            item.is_done = true;
            let (t, depth) = (item.term, item.depth + 1);
            let found = match Awaited::of(w, t) {
                Some(Awaited::Answer(claim, req, own)) => Some(self.found(w, claim, req, &own)?),
                Some(Awaited::Element(pack, index, _)) => Some(w.terms.entry(pack, index as usize)),
                Some(Awaited::Repeat(over, what, args)) => {
                    self.repeat(w, &mut q, i, over, what, &args)?;
                    continue;
                }
                None => match as_moved(w, t)? {
                    Some((claim, req, own)) => Some(self.found(w, claim, req, &own)?),
                    None => None,
                },
            };
            if let Some(found) = found {
                let before = q.items.len();
                let by = q.add(w, found, depth, &mut Set::new())?;
                q.wake(i);
                q.replace(w, i, by)?;
                // What a claim has is there together with the claim, so it comes before what uses it.
                let new: List<usize> = (before..q.items.len()).collect();
                q.start(new.iter());
                continue;
            }
            // The first claim for a type and an interface counts.
            let first = match w.is_proof(t) {
                true => w.agreed(t)?,
                false => t,
            };
            // It can have had another name before one of its arguments turned out to be something else.
            let counts = first == t || q.item(w, first)? == Some(i);
            let (code, args) = self.contents(w, t)?;
            // Too many functions with more and more arguments are reported later.
            if depth <= MAX_DEPTH {
                // What turns out to be the same with these arguments stands here more than once. It has its turn where it comes last.
                let mut inside = List::new();
                for &c in code {
                    // What has no parameters is known, so its turn has come or will come without this.
                    if w.terms.has_params(c) {
                        let c = w.fill(c, args)?;
                        let c = w.with_linked_claims(c)?;
                        let before = q.items.len();
                        let c = q.add(w, c, depth, &mut Set::new())?;
                        inside.extend(before..q.items.len());
                        inside.push(c);
                        // What only a claim has that does not count is not needed.
                        q.items[c].is_used |= counts;
                    }
                }
                q.start(inside.iter());
            }
            // What uses the term comes before what is in it.
            q.wake(i);
            if !counts {
                let by = q.add(w, first, depth, &mut Set::new())?;
                q.items[by].is_done = true;
                q.replace(w, i, by)?;
            }
        }
        Ok(())
    }
    /// Repeats what an `expand` has for the elements of a pack.
    ///
    /// Upstream copies the code for one element after the other, and what it has copied last has its turn first.
    fn repeat(
        &self,
        w: &mut World,
        q: &mut Queue,
        i: usize,
        over: TermId,
        what: (Sym, u32),
        args: &[TermId],
    ) -> Res<()> {
        let count = match w.terms.get(over) {
            Term::Pack(items) => w.terms.list(items).len(),
            _ => 0,
        };
        let terms = self.repeated.get(&what).map_or(&[][..], |t| t);
        let depth = q.items[i].depth;
        let args = w.terms.add_list(args);
        for index in 0..count {
            for &t in terms {
                w.meter.work(1);
                w.meter.check()?;
                let t = w.fill(t, args)?;
                let t = w.with_linked_claims(t)?;
                let element = |terms: &mut Terms, pack| {
                    Awaited::Element(pack, index as u32, i as u32).term(terms)
                };
                let t = w.terms.with_elements(t, &mut { element });
                let i = q.add(w, t, depth, &mut Set::new())?;
                q.items[i].is_used = true;
                q.start([i].iter());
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
        // A constructor uses the types of the fields, like the struct itself.
        let user = match w.terms.get(t) {
            Term::Composite { ty, .. } if as_lookup(w, t).is_none() => ty,
            _ => t,
        };
        Ok(match w.terms.get(user) {
            Term::Ref { sym, args } if w.kind(sym).is_callable() || is_struct(w, sym) => {
                (self.code.get(&sym).map_or(&[], |c| c), args)
            }
            _ => (&[], ListId::EMPTY),
        })
    }
}

impl Block {
    fn new(cx: GenericsId) -> Block {
        Block {
            cx,
            terms: List::new(),
            seen: Set::new(),
            left: Set::new(),
            rest: Set::new(),
            is_repeated: false,
        }
    }
    /// Adds something that the declaration uses, and before it all of which it is made.
    fn add(&mut self, w: &mut World, t: TermId) -> Res<()> {
        let is_repeated = self.is_repeated;
        let is_in = |w: &World, t| match is_repeated {
            true => w.terms.has_each(t),
            false => w.terms.has_params(t),
        };
        let is_free = |w: &World, t| is_in(w, t) && !w.terms.has_opened(t);
        let is_new = (!is_free(w, t) || w.terms.has_each(t)) && self.rest.insert(t);
        if is_new && is_repeated && !w.terms.has_each(t) {
            // It stands outside, and is only used here.
            self.terms.push(Part {
                key: w.linked_key(t)?,
                term: t,
                made_of: List::new(),
                is_fixed: true,
                is_repeated: false,
                is_outside: true,
            });
        }
        let mut open: List<(TermId, Option<List<TermId>>)> = List::from([(t, None)]);
        while let Some((t, made_of)) = open.pop() {
            w.meter.work(1);
            let key = w.linked_key(t)?;
            if let Some(parts) = made_of {
                let mut made_of = List::new();
                for p in parts {
                    made_of.push(w.linked_key(p)?);
                }
                let term = w.terms.get(t);
                let part = Part {
                    key,
                    term: t,
                    made_of,
                    is_fixed: matches!(term, Term::Each { .. } | Term::Expand { .. }),
                    is_repeated: w.terms.has_each(t),
                    is_outside: false,
                };
                let place = match term {
                    Term::Each { .. } => self.terms.len(),
                    _ => place_of(&part, self.terms.iter()),
                };
                self.terms.insert(place, part);
                continue;
            }
            if !is_in(w, t) || is_param(w, t) || !self.seen.insert(key) {
                continue;
            }
            let made_of = self.made_of(w, t)?;
            let parts = made_of.clone();
            if is_free(w, t) {
                open.push((t, Some(made_of)));
            }
            open.extend(parts.into_iter().rev().map(|p| (p, None)));
        }
        let mut open = List::from([t]);
        while let Some(t) = open.pop() {
            w.meter.work(1);
            if w.terms.has_params(t) && self.left.insert(w.linked_key(t)?) {
                open.extend(left_of(w, self.cx, t)?);
            }
        }
        Ok(())
    }
    /// What something is made of. Upstream makes these things in this order.
    fn made_of(&self, w: &mut World, t: TermId) -> Res<List<TermId>> {
        if let Some((_, args)) = w.own_claim(t)? {
            return Ok(List::from(w.terms.list(args)));
        }
        if let Term::Composite { ty, .. } = w.terms.get(t)
            && as_lookup(w, t).is_none()
        {
            let fields = fields_of_type(w, ty)?.into_iter().map(|(_, f)| f);
            return Ok([ty].into_iter().chain(fields).collect());
        }
        let ty = type_of_function(w, self.cx, t)?;
        let parts = w.terms.parts(w.terms.get(t));
        Ok(match self.is_repeated {
            true => parts.chain(ty).collect(),
            false => ty.into_iter().chain(parts).collect(),
        })
    }
    /// What has one of these keys and belongs here, in the order in which it stands in the code.
    fn in_code(&self, keys: &Set<TermId>) -> List<TermId> {
        self.only(self.terms.iter(), keys)
    }
    fn only<'a>(&self, terms: impl Iterator<Item = &'a Part>, keys: &Set<TermId>) -> List<TermId> {
        let terms = terms.filter(|p| keys.contains(&p.key) && p.is_repeated == self.is_repeated);
        terms.map(|p| p.term).collect()
    }
    /// What has one of these keys and belongs here, in the order in which upstream has it.
    fn order(&self, keys: &Set<TermId>) -> List<TermId> {
        let mut terms: List<&Part> = self.terms.iter().collect();
        // Linking copies one after the other, and puts each as far to the front as it can once more. What is repeated is copied like that again when its function gets arguments.
        let has_args = self.is_repeated && self.cx != GenericsId(0);
        for _ in 0..1 + has_args as usize {
            let mut copied: List<&Part> = List::new();
            for part in terms {
                let place = match part.is_fixed {
                    true => copied.len(),
                    false => place_of(part, copied.iter().copied()),
                };
                copied.insert(place, part);
            }
            terms = copied;
        }
        self.only(terms.into_iter(), keys)
    }
}

/// Whether something is a parameter in upstream, where a claim for `A & B` is one for `A` and one for `B`.
fn is_param(w: &World, mut t: TermId) -> bool {
    while let Some(whole) = w.whole_of_side(t) {
        t = whole;
    }
    matches!(w.terms.get(t), Term::Param(_))
}

/// How many of the terms have to stand in front of this one.
fn place_of<'a>(part: &Part, terms: impl Iterator<Item = &'a Part>) -> usize {
    let mut place = 0;
    for (i, other) in terms.enumerate() {
        if part.made_of.contains(&other.key) && !other.is_outside {
            place = i + 1;
        }
    }
    place
}

impl Queue {
    /// Adds a term after its parts, and lists all of them.
    fn add(&mut self, w: &mut World, t: TermId, depth: u32, all: &mut Set<usize>) -> Res<usize> {
        let mut open: List<(TermId, Option<List<TermId>>)> = List::from([(t, None)]);
        while let Some((t, made_of)) = open.pop() {
            w.meter.work(1);
            let key = w.linked_key(t)?;
            if let Some(&i) = self.by_key.get(&key) {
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
            let new_key = w.linked_key(now)?;
            if let Some(&i) = self.by_key.get(&new_key) {
                self.by_key.insert(key, i);
                all.insert(self.find(i));
                continue;
            }
            let i = self.items.len();
            let mut parts = List::new();
            for p in made_of {
                parts.push(self.find(self.by_key[&w.linked_key(p)?]));
            }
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
                turn: i,
            });
            self.by_key.insert(key, i);
            self.by_key.insert(new_key, i);
            all.insert(i);
        }
        Ok(self.find(self.by_key[&w.linked_key(t)?]))
    }
    /// The item of a term, if it has one.
    fn item(&self, w: &mut World, t: TermId) -> Res<Option<usize>> {
        let i = self.by_key.get(&w.linked_key(t)?);
        Ok(i.map(|&i| self.find(i)))
    }
    /// Drops everything that is not in one of these terms.
    fn keep(&mut self, terms: &Set<usize>) {
        let mut left = Set::new();
        let mut open: List<usize> = terms.iter().copied().collect();
        while let Some(i) = open.pop() {
            let i = self.find(i);
            if left.insert(i) {
                open.extend(self.items[i].parts.iter().copied());
            }
        }
        for i in 0..self.items.len() {
            let users = core::mem::take(&mut self.items[i].users);
            let users = users.into_iter().filter(|&u| left.contains(&self.find(u)));
            self.items[i].users = users.collect();
            self.items[i].is_used &= left.contains(&i);
        }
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
        let claim = w.own_claim(t)?;
        let parts: List<TermId> = match claim {
            Some((_, args)) => List::from(w.terms.list(args)),
            None => w.terms.parts(w.terms.get(t)).collect(),
        };
        let mut new = List::new();
        for &x in &parts {
            let known = self.by_key.get(&w.linked_key(x)?);
            new.push(known.map_or(x, |&i| self.items[self.find(i)].term));
        }
        if new == parts {
            return Ok(t);
        }
        if claim.is_some() {
            let args = w.terms.add_list(&new);
            return Ok(w.claim_with(t, args));
        }
        let mut new = new.into_iter();
        let next = &mut |_: &mut Terms, x, _| new.next().unwrap_or(x);
        Ok(w.terms.rebuild(t, next))
    }
    /// Puts another item in the place of one, also in everything that it is a part of.
    ///
    /// What is the same after that becomes one item, and it keeps the turn of the item that was there before.
    fn replace(&mut self, w: &mut World, old: usize, by: usize) -> Res<()> {
        // A claim can count under a name that it had before one of its arguments turned out to be something else.
        if old == by {
            return Ok(());
        }
        self.items[old].same_as = Some(by);
        let mut changed = List::from([old]);
        let mut at = 0;
        while at < changed.len() {
            let i = changed[at];
            at += 1;
            let now = self.find(i);
            let users = match now == i {
                true => self.items[i].users.clone(),
                false => {
                    let users = core::mem::take(&mut self.items[i].users);
                    self.items[now].users.extend(users.iter().copied());
                    users
                }
            };
            for u in users.into_iter().rev() {
                w.meter.work(1);
                if self.items[u].same_as.is_some() {
                    continue;
                }
                let before = self.items[u].term;
                let term = self.with_current_parts(w, before)?;
                if term == before {
                    continue;
                }
                let key = w.linked_key(term)?;
                match self.by_key.get(&key).map(|&v| self.find(v)) {
                    Some(v) if v != u => self.items[u].same_as = Some(v),
                    _ => {
                        self.by_key.insert(key, u);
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
        // When a part of them changes, upstream goes on with the last one of several items that are the same.
        let mut seen = Set::new();
        for k in (0..self.items[i].users.len()).rev() {
            let user = self.items[i].users[k];
            let now = self.find(user);
            if seen.insert(now) {
                self.items[now].turn = user;
            }
        }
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
    /// Whether this is the turn of an item that still has to get its arguments.
    fn is_needed(&self, i: usize) -> bool {
        let item = &self.items[self.find(i)];
        let is_open = !item.is_done && item.turn == i;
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
            let term = w.terms.get(item.term);
            let is_copied = match term {
                Term::Ref { sym, .. } => !w.magic.contains_key(&sym),
                Term::Proj { .. } => true,
                _ => Awaited::of(w, item.term).is_some(),
            };
            if is_copied {
                return false;
            }
            // Upstream does not ask what the claims for the elements of a pack wait for.
            if !matches!(term, Term::Pack(_)) || !w.is_proof(item.term) {
                open.extend(item.parts.iter().copied());
            }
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

impl Awaited {
    /// The term that stands for it.
    fn term(self, terms: &mut Terms) -> TermId {
        let (ty, kind, a, b, rest) = match self {
            Awaited::Answer(claim, req, own) => (claim, 0, 0, req.0, own),
            Awaited::Element(pack, index, by) => (pack, 1, index, by, List::new()),
            Awaited::Repeat(over, (s, index), args) => (over, 2, index, s.0, args),
        };
        let what = kind << 62 | u64::from(a) << 32 | u64::from(b);
        let what = terms.value(TermId::VOID, what);
        let items: List<TermId> = [what].into_iter().chain(rest).collect();
        let items = terms.add_list(&items);
        terms.add(Term::Composite { ty, items })
    }
    fn of(w: &World, t: TermId) -> Option<Awaited> {
        let Term::Composite { ty, items } = w.terms.get(t) else {
            return None;
        };
        let (&what, rest) = w.terms.list(items).split_first()?;
        // No constant has a part of the type `void`.
        let what = match w.terms.get(what) {
            Term::Value { ty, bits } if ty == TermId::VOID => bits,
            _ => return None,
        };
        let (a, b) = ((what << 2 >> 34) as u32, what as u32);
        Some(match what >> 62 {
            0 => Awaited::Answer(ty, Sym(b), List::from(rest)),
            1 => Awaited::Element(ty, a, b),
            _ => Awaited::Repeat(ty, (Sym(b), a), List::from(rest)),
        })
    }
    /// What has to be there before its turn can come.
    fn parts(self) -> List<TermId> {
        match self {
            Awaited::Answer(first, _, rest) | Awaited::Repeat(first, _, rest) => {
                [first].into_iter().chain(rest).collect()
            }
            Awaited::Element(pack, ..) => List::from([pack]),
        }
    }
}

/// What some code looks up in a claim that it only knows to exist, with the own arguments of the requirement.
fn looked_up(w: &mut World, claim: TermId, req: Sym, own: &[TermId]) -> TermId {
    Awaited::Answer(claim, req, List::from(own)).term(&mut w.terms)
}

/// The claim in which something is looked up, the requirement, and its own arguments.
fn as_lookup(w: &World, t: TermId) -> Option<(TermId, Sym, List<TermId>)> {
    match Awaited::of(w, t)? {
        Awaited::Answer(claim, req, own) => Some((claim, req, own)),
        _ => None,
    }
}

/// A part of a claim and the claim, when that one has turned out to be another claim, which has something else there.
fn as_moved(w: &mut World, t: TermId) -> Res<Option<(TermId, Sym, List<TermId>)>> {
    let Term::Proj { witness, req, args } = w.terms.get(t) else {
        return Ok(None);
    };
    let has_moved = w.is_proof(t) && w.norm(t)? != t;
    let own = List::from(w.terms.list(args));
    Ok(has_moved.then_some((witness, req, own)))
}

/// The type of a function, also of one that is looked up in a claim.
fn type_of_function(w: &mut World, cx: GenericsId, t: TermId) -> Res<Option<TermId>> {
    let (sym, args) = match w.terms.get(t) {
        Term::Ref { sym, args } => (sym, args),
        Term::Proj { witness, req, args } if w.has_function_type(req) => {
            (req, w.requirement_args(cx, witness, args)?)
        }
        _ => return Ok(None),
    };
    match w.has_function_type(sym) {
        true => w.function_type(sym, args).map(Some),
        false => Ok(None),
    }
}

/// What stands in a term after upstream has dropped the parameters of structs that their fields do not depend on.
fn left_of(w: &mut World, cx: GenericsId, t: TermId) -> Res<List<TermId>> {
    if let Some((_, args)) = w.own_claim(t)? {
        return Ok(List::from(w.terms.list(args)));
    }
    let term = w.terms.get(t);
    let mut parts = match term {
        Term::Ref { sym, args } => used_args(w, sym, args)?,
        // A constructor gets all arguments of the type.
        Term::Composite { ty, .. } if as_lookup(w, t).is_none() => {
            let mut all = List::from([ty]);
            all.extend(w.terms.parts(w.terms.get(ty)));
            all.extend(fields_of_type(w, ty)?.into_iter().map(|(_, f)| f));
            all
        }
        _ => w.terms.parts(term).collect(),
    };
    parts.extend(type_of_function(w, cx, t)?);
    Ok(parts)
}

/// The calls whose arguments do something, by the first instruction that is one of the arguments. Of several calls the inner ones come first.
fn calls_around(body: &Body<Generic>) -> Map<InstId, List<InstId>> {
    let mut calls: Map<InstId, List<InstId>> = Map::new();
    let mut open = List::from([body.root]);
    while let Some(region) = open.pop() {
        let ids = body.insts_of(region);
        // The place of a call is its parenthesis, so what stands directly before it here and behind it in the source is in its arguments.
        let mut firsts: List<usize> = List::new();
        for (at, &id) in ids.iter().enumerate() {
            let i = &body.insts[id];
            let mut first = at;
            while first > 0 && body.insts[ids[first - 1]].loc > i.loc {
                first = firsts[first - 1];
            }
            firsts.push(first);
            if first < at && (i.op.names_function() || i.op == Op::Make) {
                calls.get_or_insert_with(ids[first], List::new).push(id);
            }
            open.extend(i.regions.iter());
        }
    }
    calls
}

/// What gets its type from an element of a pack that has only one type, with [`Term::Each`] in the place of the type.
///
/// Such an element is used like any other value of the type. Upstream does not see that all elements have the same one, so it repeats all of this for each of them.
#[derive(Default)]
struct OfElements {
    types: Map<ValueId, TermId>,
    /// The functions that are called with them.
    functions: Map<InstId, TermId>,
}

impl OfElements {
    fn ty(&self, body: &Body<Generic>, v: ValueId) -> TermId {
        self.types.get(&v).copied().unwrap_or(body.values[v])
    }
    fn function(&self, body: &Body<Generic>, id: InstId) -> TermId {
        let own = self.functions.get(&id).copied();
        own.unwrap_or(TermId(body.insts[id].data))
    }
    fn new(w: &mut World, cx: GenericsId, body: &Body<Generic>) -> Res<OfElements> {
        let mut all = OfElements::default();
        for id in body.walk() {
            all.look_at(w, cx, body, id)?;
        }
        Ok(all)
    }
    fn look_at(
        &mut self,
        w: &mut World,
        cx: GenericsId,
        body: &Body<Generic>,
        id: InstId,
    ) -> Res<()> {
        let i = &body.insts[id];
        let args = body.args(id).iter().map(|a| match a.operand::<TermId>() {
            Operand::Value(v) => Some(v),
            Operand::Const(_) => None,
        });
        let Some(result) = i.results.first() else {
            return Ok(());
        };
        if i.op == Op::Each {
            let of = args.flatten().next().map(|v| body.values[v]);
            let pack = of.map(|t| w.tuple_pack(t).unwrap_or(t));
            if let Some(pack) = pack
                && matches!(w.terms.get(pack), Term::Pack(_))
                && !w.terms.has_each(body.values[result])
            {
                self.types.insert(result, w.terms.each(pack, 0));
            }
            return Ok(());
        }
        if i.op != Op::Call || self.types.is_empty() {
            return Ok(());
        }
        let Term::Ref { sym, args: own } = w.terms.get(TermId(i.data)) else {
            return Ok(());
        };
        let mut own = List::from(w.terms.list(own));
        let params = w.terms.identity(own.len() as u32);
        let ty = w.function_type(sym, params)?;
        let Term::Func {
            params,
            result: gives,
            ..
        } = w.terms.get(ty)
        else {
            return Ok(());
        };
        let mut found: Map<u32, TermId> = Map::new();
        for (&param, arg) in w.terms.list(params).iter().zip(args) {
            if let Some(&ty) = arg.and_then(|v| self.types.get(&v)) {
                fit(w, param, ty, &mut found, &mut Set::new());
            }
        }
        if found.is_empty() {
            return Ok(());
        }
        for (&at, &t) in found.iter() {
            own[at as usize] = t;
        }
        let g = w.generics(sym)?;
        for at in 0..own.len() {
            let p = w.generics_table[g].params[at];
            let all = w.terms.add_list(&own);
            let subject = w.fill(p.subject, all)?;
            if matches!(p.kind, ParamKind::Conforms { .. }) && w.terms.has_each(subject) {
                let interface = w.fill(p.ty, all)?;
                if let Some(proof) = w.find_proof(cx, subject, interface)? {
                    own[at] = proof;
                }
            }
        }
        let own = w.terms.add_list(&own);
        let gives = w.fill(gives, own)?;
        if w.terms.has_each(gives) {
            self.types.insert(result, gives);
        }
        self.functions
            .insert(id, w.terms.add(Term::Ref { sym, args: own }));
        Ok(())
    }
}

/// Finds what stands in a term where a pattern has parameters.
///
/// `seen` has the pairs that are done. A type can have the same part in many places, and then twice as often with each level.
fn fit(
    w: &World,
    pattern: TermId,
    t: TermId,
    found: &mut Map<u32, TermId>,
    seen: &mut Set<(TermId, TermId)>,
) {
    if !w.terms.has_params(pattern) || !seen.insert((pattern, t)) {
        return;
    }
    match (w.terms.get(pattern), w.terms.get(t)) {
        (Term::Param(at), _) => _ = found.get_or_insert_with(at, || t),
        (a, b) if core::mem::discriminant(&a) == core::mem::discriminant(&b) => {
            for (a, b) in w.terms.parts(a).zip(w.terms.parts(b)) {
                fit(w, a, b, found, seen);
            }
        }
        _ => {}
    }
}

/// Stands for the constructor of a struct.
fn made_value(w: &mut World, ty: TermId) -> TermId {
    let items = ListId::EMPTY;
    w.terms.add(Term::Composite { ty, items })
}

/// What upstream needs to make a value, in the order in which it comes to it. A constructor stands behind what it gets.
fn makers(w: &mut World, first: Value) -> Res<List<TermId>> {
    let mut out = List::new();
    let mut seen = Set::new();
    let mut open = List::from([first]);
    while let Some(next) = open.pop() {
        w.meter.work(1);
        match next {
            Value::Is(t) => out.push(t),
            Value::Empty(ty) => {
                if seen.insert(ty) {
                    out.push(ty);
                    let inside = match w.as_array(ty) {
                        Some((element, _)) => List::from([element]),
                        None => fields_of_type(w, ty)?.into_iter().map(|(_, f)| f).collect(),
                    };
                    open.extend(inside.into_iter().rev().map(Value::Empty));
                }
            }
            Value::Whole(t) => {
                let Term::Composite { ty, items } = w.terms.get(t) else {
                    out.push(t);
                    continue;
                };
                if !seen.insert(t) {
                    continue;
                }
                let (fields, items) = (fields_of_type(w, ty)?, List::from(w.terms.list(items)));
                if fields.is_empty() && items.is_empty() {
                    open.push(Value::Empty(ty));
                    continue;
                }
                let mut parts = List::new();
                for i in 0..fields.len().max(items.len()) {
                    parts.push(match items.get(i) {
                        Some(&item) => Value::of_field(w, fields.get(i), item),
                        None => Value::left_out(w, fields[i]),
                    });
                }
                open.push(Value::Is(match fields.is_empty() {
                    true => ty,
                    false => made_value(w, ty),
                }));
                open.extend(parts.into_iter().rev());
            }
        }
    }
    Ok(out)
}

/// A value that upstream makes, or only what is needed for it.
enum Value {
    Whole(TermId),
    /// A value of this type for which no constructor is called.
    Empty(TermId),
    Is(TermId),
}

impl Value {
    /// What a field gets that has no value in the code. The first type is how the struct declares it.
    fn left_out(w: &mut World, (declared, ty): (TermId, TermId)) -> Value {
        match w.terms.get(declared) {
            Term::Ref { sym, .. } if is_struct(w, sym) => Value::Whole(made_value(w, ty)),
            _ if w.as_array(declared).is_some() => Value::Empty(ty),
            // Of a parameter the constructor only knows that it is a type.
            _ => Value::Is(ty),
        }
    }
    fn of_field(w: &mut World, field: Option<&(TermId, TermId)>, item: TermId) -> Value {
        match (field, w.terms.get(item)) {
            (Some(&field), Term::Composite { items, .. }) if items == ListId::EMPTY => {
                Value::left_out(w, field)
            }
            _ => Value::Whole(item),
        }
    }
}

/// Whether this is a struct with fields that the compiler knows.
fn is_struct(w: &World, sym: Sym) -> bool {
    w.kind(sym) == Kind::Struct && !w.magic.contains_key(&sym)
}

/// The types of the fields of a struct, after the struct that it inherits from.
fn field_types(w: &mut World, s: Sym) -> Res<List<TermId>> {
    let mut out = List::new();
    let base = w.struct_base(s)?;
    for f in base.into_iter().chain(w.fields_of(s)?) {
        out.push(w.type_of(f)?);
    }
    Ok(out)
}

/// The types of the fields that a type has, as the struct declares them and with the arguments of the type.
fn fields_of_type(w: &mut World, ty: TermId) -> Res<List<(TermId, TermId)>> {
    let Term::Ref { sym, args } = w.terms.get(ty) else {
        return Ok(List::new());
    };
    if !is_struct(w, sym) {
        return Ok(List::new());
    }
    let mut out = List::new();
    for declared in field_types(w, sym)? {
        out.push((declared, w.fill(declared, args)?));
    }
    Ok(out)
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
    if let Some(awaited) = Awaited::of(w, t) {
        return Ok(awaited.parts());
    }
    let term = w.terms.get(t);
    let Term::Ref { sym, args } = term else {
        return Ok(w.terms.parts(term).collect());
    };
    if args == ListId::EMPTY {
        return Ok(List::new());
    }
    let used = used_args(w, sym, args)?;
    Ok([bare(w, sym)].into_iter().chain(used).collect())
}

/// The arguments that upstream leaves to a declaration. It drops the parameters of a struct that its fields do not depend on.
fn used_args(w: &mut World, sym: Sym, args: ListId) -> Res<List<TermId>> {
    let used = w.used_args(sym)?;
    let is_used = |i: usize| used.as_ref().is_none_or(|u| u[i]);
    let args = w.terms.list(args).iter().enumerate();
    Ok(args.filter(|&(i, _)| is_used(i)).map(|(_, &t)| t).collect())
}
