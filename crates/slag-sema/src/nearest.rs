//! Which claim counts when several declarations say how one type conforms to an interface.
//!
//! Each part of a type brings a line of interfaces. A part is an interface that the type claims, a constraint about it, or an extension. Its claim stands first, and behind it what follows from the claim.
//! All lines become one, in which an interface stands before those that it inherits from. Of several claims the one that is the fewest steps away counts, and of equal ones the first.
//!
//! With another claim a type has other members, and a program with other members is another program. So the order is the one that upstream has, also where another one would be as good.

use crate::conform::MAX_INHERITED;
use crate::knowledge::Promise;
use crate::world::*;
use core::cmp::Reverse;
use slag_base::{List, Map};
use slag_ir::{ListId, Sym, Term, TermId};

/// How far away from a type a claim is. The smallest one counts.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Debug)]
struct Distance {
    /// The interfaces on the way, and the extension that makes the claim.
    steps: u32,
    /// An extension for all types that conform to something.
    is_general: bool,
    /// A module makes the claim that the request does not name. Extensions for many types come one after the other, whoever has them.
    is_imported: bool,
    by_extension: bool,
    /// Modules that make the same claim replace each other when they are linked, so the last one is left.
    module: Option<Reverse<u32>>,
}

/// Where a line stands among the lines of a type.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Part {
    /// The extension in which we are, when the type is what it extends.
    Around,
    /// What the type claims itself, or what a constraint says about it.
    Claim,
    Extension,
}

/// What one part of a type brings.
#[derive(Clone, Debug)]
pub(crate) struct Line {
    pub part: Part,
    pub claims: List<Claimed>,
}

/// An interface to which a type conforms because of one of its parts.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Claimed {
    pub promise: Promise,
    far: Distance,
}

/// One interface in the line of another one.
#[derive(Clone, Copy)]
struct Inherited {
    /// Its number in the order in which they were found.
    interface: usize,
    steps: u32,
    /// The first step on the way there: the clause, the interface that it names, and the place in the line of that one.
    way: Option<(Sym, usize, usize)>,
}

/// Makes one line of several. Gives for each thing the line that counts and its place in there.
///
/// A line has the numbers of the things, all of them below `count`, and how far away they are.
fn join<F: Copy + Ord>(lines: &[List<(usize, F)>], count: usize) -> List<(usize, usize)> {
    let mut fronts: List<usize> = lines.iter().map(|_| 0).collect();
    // In how many lines something stands in front of a thing.
    let mut behind: List<u32> = (0..count).map(|_| 0).collect();
    let mut is_out: List<bool> = (0..count).map(|_| false).collect();
    for line in lines {
        for &(i, _) in line.iter().skip(1) {
            behind[i] += 1;
        }
    }
    let mut out = List::new();
    let mut first = 0;
    while first < lines.len() {
        let front = |l: usize| lines[l].get(fronts[l]).copied();
        if front(first).is_none() {
            first += 1;
            continue;
        }
        // When something stands in front of everything, the lines contradict each other, and the first one is right.
        let is_free = |&l: &usize| front(l).is_some_and(|(i, _)| behind[i] == 0);
        let free = (first..lines.len()).find(is_free).unwrap_or(first);
        let Some((thing, mut least)) = front(free) else {
            break;
        };
        let mut nearest = free;
        for l in first..lines.len() {
            if let Some((i, far)) = front(l)
                && i == thing
                && far < least
            {
                (nearest, least) = (l, far);
            }
        }
        out.push((nearest, fronts[nearest]));
        is_out[thing] = true;
        for l in first..lines.len() {
            while let Some(&(i, _)) = lines[l].get(fronts[l])
                && is_out[i]
            {
                fronts[l] += 1;
                if let Some(&(next, _)) = lines[l].get(fronts[l]) {
                    behind[next] -= 1;
                }
            }
        }
    }
    out
}

/// What is left of the clauses with `A & B` when the first sides are claimed. All of it is an interface with its proof.
#[derive(Default)]
pub(crate) struct Pairs {
    pub further: List<(TermId, TermId)>,
    pub whole: List<(TermId, TermId)>,
}

impl World {
    /// An interface with all that it inherits from, each with the proof that the type conforms to it.
    pub(crate) fn inherited(
        &mut self,
        interface: TermId,
        ty: TermId,
        proof: TermId,
    ) -> Res<List<Promise>> {
        let mut found: List<Promise> = List::new();
        // Which clause of which interface leads to which one, all by their numbers.
        let mut clauses: List<(usize, Sym, usize)> = List::new();
        let mut is_twice = false;
        let mut todo = List::from([(interface, proof, 0, None)]);
        while let Some((interface, proof, up, by)) = todo.pop() {
            let Term::Ref { sym, .. } = self.terms.get(interface) else {
                continue;
            };
            // Proofs lie in each other as interfaces do, and one that is too large has become an error.
            if self.kind(sym) != Kind::Interface || proof == TermId::ERROR {
                continue;
            }
            let known = found.iter().position(|p| p.interface == interface);
            let number = known.unwrap_or(found.len());
            clauses.extend(by.map(|(from, clause)| (from, clause, number)));
            if known.is_some() {
                is_twice = true;
                continue;
            }
            let args = self.inside(interface, ty, proof);
            found.push(Promise {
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
                    let proof = self.follow(proof, b);
                    todo.insert(next, (base, proof, up + 1, Some((number, b))));
                }
            }
        }
        match is_twice {
            true => self.shortest_ways(&found, &clauses, ty),
            // Nothing stands in two lines, so they follow each other.
            false => Ok(found),
        }
    }
    /// The interfaces that somebody claims who names this one: both sides of `A & B`, and otherwise only itself.
    pub(crate) fn sides(&mut self, interface: TermId, proof: TermId) -> List<(TermId, TermId)> {
        let mut out = List::new();
        let mut todo = List::from([(interface, proof)]);
        while let Some((interface, proof)) = todo.pop() {
            let Some((a, b)) = self.both_parts(interface) else {
                out.push((interface, proof));
                continue;
            };
            let clauses = self.children_of(self.known.both).iter().copied();
            let clauses: List<Sym> = clauses.filter(|&s| self.kind(s) == Kind::Base).collect();
            // The left side comes first, so it is put there last.
            for (side, &clause) in [a, b].into_iter().zip(&clauses).rev() {
                let proof = self.follow(proof, clause);
                todo.push((side, proof));
            }
        }
        out
    }
    /// What a clause of a type or an extension claims in its own place.
    ///
    /// Of `A & B` that is `A`. As upstream has it, the type claims the other side after everything that it names, so `pairs` keeps that.
    pub(crate) fn first_side(
        &mut self,
        interface: TermId,
        proof: TermId,
        pairs: &mut Pairs,
    ) -> (TermId, TermId) {
        let mut sides = self.sides(interface, proof).into_iter();
        let first = sides.next().unwrap_or((interface, proof));
        pairs.further.extend(sides);
        if first.0 != interface {
            pairs.whole.push((interface, proof));
        }
        first
    }
    /// The proof for what an interface inherits from.
    fn follow(&mut self, witness: TermId, req: Sym) -> TermId {
        self.terms.add(Term::Proj {
            witness,
            req,
            args: ListId::EMPTY,
        })
    }
    /// The line of the first interface, when there is more than one way to some of the others.
    fn shortest_ways(
        &mut self,
        found: &[Promise],
        clauses: &[(usize, Sym, usize)],
        ty: TermId,
    ) -> Res<List<Promise>> {
        let mut lines: List<Option<List<Inherited>>> = found.iter().map(|_| None).collect();
        // The lines of what an interface inherits from come before its own. In a circle, which is reported elsewhere, one has to begin without them.
        let mut left: List<usize> = (0..found.len()).collect();
        while !left.is_empty() {
            self.meter.work(left.len());
            let before = left.len();
            for at in (0..left.len()).rev() {
                let n = left[at];
                let own = || clauses.iter().filter(move |c| c.0 == n);
                if own().all(|c| lines[c.2].is_some()) || at == 0 && left.len() == before {
                    let step = u32::from(found[n].scope != self.known.both);
                    let line = own_line(n, step, own(), &lines, found.len());
                    self.meter.work(line.len());
                    lines[n] = Some(line);
                    left.remove(at);
                }
            }
        }
        let line = |l: usize| lines[l].as_deref().unwrap_or_default();
        let mut out = List::new();
        for i in line(0) {
            let (
                Promise {
                    scope, interface, ..
                },
                mut proof,
            ) = (found[i.interface], found[0].proof);
            let mut way = i.way;
            while let Some((clause, next, place)) = way {
                proof = self.follow(proof, clause);
                way = line(next).get(place).and_then(|i| i.way);
            }
            out.push(Promise {
                scope,
                args: self.inside(interface, ty, proof),
                interface,
                proof,
            });
        }
        Ok(out)
    }
    /// The line of a part of a type.
    pub(crate) fn line_of(&self, part: Part, promises: &[Promise]) -> Line {
        let claims = promises.iter().map(|&promise| {
            let far = self.distance(promise.proof);
            // Nothing goes before what stands around us, when it is as near.
            let far = match part {
                Part::Around => Distance {
                    steps: far.steps,
                    ..Distance::default()
                },
                _ => far,
            };
            Claimed { promise, far }
        });
        Line {
            part,
            claims: claims.collect(),
        }
    }
    /// Makes one line of several.
    pub(crate) fn join_lines(&mut self, lines: &[Line]) -> List<Claimed> {
        let mut numbers: Map<TermId, usize> = Map::new();
        let all = || lines.iter().flat_map(|l| l.claims.iter().copied());
        self.meter.work(lines.len() + all().count());
        for c in all() {
            let next = numbers.len();
            numbers.get_or_insert_with(c.promise.interface, || next);
        }
        if numbers.len() == all().count() {
            return all().collect();
        }
        let place = |c: &Claimed| (numbers[&c.promise.interface], c.far);
        let places: List<List<_>> = lines
            .iter()
            .map(|l| l.claims.iter().map(place).collect())
            .collect();
        let joined = join(&places, numbers.len());
        joined
            .into_iter()
            .map(|(l, at)| lines[l].claims[at])
            .collect()
    }
    /// What follows from the claim of an extension although its constraints say it already.
    ///
    /// Inside of the extension the constraint is nearer, so the claim itself has nothing more to say about it than the proof that the extension was given.
    pub(crate) fn follow_constraints(
        &mut self,
        e: Sym,
        args: ListId,
        ty: TermId,
        line: &mut Line,
    ) -> Res<()> {
        if line.claims.iter().all(|c| c.far.steps < 2) {
            return Ok(());
        }
        let target = self.type_of(e)?;
        let g = self.generics(e)?;
        let mut asked: List<(TermId, u32, TermId)> = List::new();
        for i in 0..self.generics_table[g].params.len() {
            let p = self.generics_table[g].params[i];
            if !matches!(p.kind, ParamKind::Conforms { .. }) || p.subject != target {
                continue;
            }
            let Some(&given) = self.terms.list(args).get(i) else {
                continue;
            };
            let interface = self.fill(p.ty, args)?;
            let (way, _) = self.claimant(given);
            for p in self.inherited(interface, ty, given)? {
                let steps = self.claimant(p.proof).0 - way;
                asked.push((p.interface, steps, p.proof));
            }
        }
        for c in line.claims.iter_mut() {
            let p = &mut c.promise;
            let nearer = |a: &&(TermId, u32, TermId)| a.0 == p.interface && a.1 < c.far.steps;
            if c.far.steps > 1
                && let Some(&(_, _, proof)) = asked.iter().filter(nearer).min_by_key(|a| a.1)
            {
                (p.proof, p.args) = (proof, self.inside(p.interface, ty, proof));
            }
        }
        Ok(())
    }
    /// The declaration that makes the claim with which a proof begins, and how many interfaces are on the way to it.
    pub(crate) fn claimant(&self, mut proof: TermId) -> (u32, Sym) {
        let mut steps = 0;
        // What an interface says about its associated types is no way through another interface.
        while let Term::Proj { witness, req, .. } = self.terms.get(proof)
            && self.kind(self.syms[req].parent) == Kind::Interface
        {
            // Who names `A & B` names both.
            steps += u32::from(self.syms[req].parent != self.known.both);
            proof = witness;
        }
        let by = match self.terms.get(proof) {
            Term::Ref { sym, .. } => self.syms[sym].parent,
            _ => Sym::NONE,
        };
        (steps, by)
    }
    /// Whether a claim says about a type parameter just what a constraint says, with which the proof `known` begins.
    ///
    /// The members beside the claim count then, as if there were no constraint.
    pub(crate) fn repeats(&mut self, cx: GenericsId, claim: TermId, known: TermId) -> Res<bool> {
        let [claim, known] = [claim, known].map(|mut proof| {
            while let Term::Proj { witness, .. } = self.terms.get(proof) {
                proof = witness;
            }
            proof
        });
        let is_constraint = matches!(self.terms.get(known), Term::Param(_));
        Ok(is_constraint && self.proven(cx, claim)? == self.proven(cx, known)?)
    }
    /// How far away from a type the claim is that a proof begins with.
    fn distance(&self, proof: TermId) -> Distance {
        let (steps, by) = self.claimant(proof);
        let by_extension = !by.is_none() && self.kind(by) == Kind::Extension;
        let is_general = by_extension && self.is_general(by);
        let by_program = !by.is_none() && !self.has(by, flag::LIBRARY);
        let turn = (by_program && !is_general).then(|| self.modules[self.module_of(by)].turn);
        Distance {
            steps: steps + u32::from(by_extension),
            is_general,
            is_imported: turn.is_some_and(|t| t.is_imported),
            by_extension,
            module: turn.map(|t| Reverse(t.at)),
        }
    }
}

/// What an interface inherits from, with the interface itself in front. The lines of its bases are there already, and they are one `step` away.
fn own_line<'a>(
    interface: usize,
    step: u32,
    clauses: impl Iterator<Item = &'a (usize, Sym, usize)>,
    lines: &[Option<List<Inherited>>],
    count: usize,
) -> List<Inherited> {
    let itself = Inherited {
        interface,
        steps: 0,
        way: None,
    };
    let mut out = List::from([itself]);
    let bases: List<(Sym, usize)> = clauses.map(|&(_, clause, base)| (clause, base)).collect();
    let line = |base: usize| lines[base].as_deref().unwrap_or_default();
    let places: List<List<(usize, u32)>> = bases
        .iter()
        .map(|&(_, base)| line(base).iter().map(|i| (i.interface, i.steps)).collect())
        .collect();
    for (l, place) in join(&places, count) {
        let (clause, base) = bases[l];
        let i = line(base)[place];
        if i.interface != interface {
            out.push(Inherited {
                steps: i.steps + step,
                way: Some((clause, base, place)),
                ..i
            });
        }
    }
    out
}
