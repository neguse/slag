//! Finds the generic arguments that a use leaves out.
//!
//! The declaration that is used and the place that uses it both have parameters, and both count from 0.
//! Terms of the declaration are therefore never mixed with terms of the user: a parameter of the declaration only stands on the left side of [`Infer::unify`], and what is found belongs to the user.

use crate::check::Fx;
use crate::world::*;
use slag_base::{List, Map, Set};
use slag_ir::{Calc, ListId, Scalar, Term, TermId};

/// The cost of an optional constraint that does not hold, so that another function whose constraints all hold goes first.
const UNFULFILLED: u32 = 150;
/// What a conversion costs that can lose a part of the value.
pub(crate) const LOSSY: u32 = 900;

/// The cost of passing an array whose length is known where any length is accepted.
pub(crate) const LENGTH: u32 = 30;

#[derive(Clone, Copy, Debug)]
struct Found {
    term: TermId,
    /// The program wrote it, or an argument that is written to has this type. It does not give way to another candidate.
    fixed: bool,
    /// Only a guess, which any other candidate replaces.
    weak: bool,
}

/// All arguments of a declaration.
#[derive(Clone, Copy, Debug)]
pub struct Solved {
    pub args: ListId,
    /// What it costs that arguments had to become another type to fulfil a constraint.
    pub cost: u32,
}

/// Why the arguments could not be found.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Unsolved {
    /// Nothing says what this parameter is. `asked` is set when a constraint speaks of one that is not known, which has another number.
    Missing { param: u32, asked: bool },
    /// Two uses of this parameter need different things.
    Conflict(u32, TermId, TermId),
    /// The type does not conform to the interface.
    Proof(TermId, TermId),
    /// The same, and the second type does, but the first one does not become that one by itself.
    NoStep(TermId, TermId, TermId),
    /// `where` asks for two equal types. The first number is that of the constraint, here and in the next two.
    NotEqual(u32, TermId, TermId),
    /// `where` asks for a conversion from the second type to the first.
    NoConversion(u32, TermId, TermId),
    /// The same, and there is one, but it has to be written.
    OnlyExplicit(u32, TermId, TermId),
    /// `where` asks for a function, and this is another type.
    NotDerivable(u32, TermId),
    /// `where` asks for a pack with elements, and this one has none.
    Empty,
    /// Nothing says whether it has some.
    MaybeEmpty,
    /// `where` asks for a pack of another size.
    OtherCount { wanted: i64, is: i64 },
    /// Nothing says whether it has that size.
    AnyCount,
}

impl Unsolved {
    /// The constraint that asks for something else than what is there, and the number of the message when the program writes the arguments.
    pub(crate) fn constraint(self, g: &Generics) -> Option<(GenericParam, u32)> {
        let (Unsolved::NotEqual(i, ..)
        | Unsolved::NoConversion(i, ..)
        | Unsolved::OnlyExplicit(i, ..)
        | Unsolved::NotDerivable(i, _)) = self
        else {
            return None;
        };
        let p = *g.params.get(i as usize)?;
        let number = match p.kind {
            ParamKind::Convert { implicit: true } => 38042,
            ParamKind::Convert { implicit: false } => 38043,
            ParamKind::Derivable => 30316,
            _ => 38029,
        };
        Some((p, number))
    }
}

pub struct Infer {
    generics: GenericsId,
    found: List<Option<Found>>,
    conflict: Option<Unsolved>,
    /// Types have to be equal. Nothing is converted.
    pub exact: bool,
    /// The argument is written to, so its type has to stay.
    pub writes: bool,
    /// The arguments of the call say what is in a pack, unless it is written. One that nothing speaks of is empty.
    pub in_call: bool,
    /// Which large parts of two types have been compared, and whether they were equal.
    compared: Map<(TermId, TermId), bool>,
    cost: u32,
    /// The part of it that [`Infer::promote`] has found, and how often that has changed a type.
    promoted: (u32, u32),
}

/// What one element of an expansion says about the packs in its pattern.
#[derive(Default)]
struct Element {
    /// The entry that each pack has there.
    packs: Map<u32, TermId>,
    /// The large parts that have been compared.
    compared: Set<(TermId, TermId)>,
}

/// What is next in [`Infer::promote`].
#[derive(Clone, Copy)]
enum Step {
    /// Whether a type conforms, by the number of the constraint.
    Ask(usize),
    /// Another type for a parameter.
    Take(usize, TermId),
}

impl Infer {
    pub fn new(w: &World, generics: GenericsId) -> Infer {
        let mut found = List::new();
        found.resize(w.generics_table[generics].params.len(), None);
        Infer {
            generics,
            found,
            conflict: None,
            exact: false,
            writes: false,
            in_call: false,
            compared: Map::new(),
            cost: 0,
            promoted: (0, 0),
        }
    }
    /// Sets the argument for a parameter.
    pub fn give(&mut self, i: usize, term: TermId) {
        self.found[i] = Some(Found {
            term,
            fixed: true,
            weak: false,
        });
    }
    /// Takes parameter `j` of the declaration that asks for parameter `i`, if nothing has said anything about either and both are of one kind.
    pub fn stand_in(&mut self, w: &mut World, cx: GenericsId, i: usize, j: u32) -> Res<()> {
        let p = w.generics_table[self.generics].params[i];
        let q = w.generics_table[cx].params[j as usize];
        let mut known = self.found.iter().flatten();
        let is_used = known.any(|f| w.terms.any_param(f.term, &mut |n| n == j));
        if self.found[i].is_some() || is_used || p.kind != q.kind {
            return Ok(());
        }
        let mut term = w.terms.param(j);
        if p.kind == ParamKind::Value {
            let Some(ty) = self.preview(w, p.ty)? else {
                return Ok(());
            };
            if ty != q.ty {
                term = w.terms.calc(Calc::Cast, ty, &[term]);
            }
        }
        self.give(i, term);
        Ok(())
    }
    /// The parameter that stands for the length of an array of any length.
    pub fn length_of(&self, w: &World, p: TermId) -> Option<usize> {
        let (_, n) = w.as_array(p)?;
        let Term::Param(i) = w.terms.get(n) else {
            return None;
        };
        let params = &w.generics_table[self.generics].params;
        let is_length = params
            .get(i as usize)
            .is_some_and(|p| p.kind == ParamKind::Length);
        is_length.then_some(i as usize)
    }
    fn ready(&self, w: &World, t: TermId) -> bool {
        !w.terms.any_param(t, &mut |n| {
            self.found.get(n as usize).is_none_or(|f| f.is_none())
        })
    }
    /// The term with everything filled in that has been found. Only for terms that are [`Infer::ready`].
    fn filled(&self, w: &mut World, t: TermId) -> Res<TermId> {
        let args: List<TermId> = self
            .found
            .iter()
            .map(|f| f.map_or(TermId::ERROR, |f| f.term))
            .collect();
        let args = w.terms.add_list(&args);
        w.fill(t, args)
    }
    /// The same for a parameter type of the declaration, if everything in it is known.
    pub fn preview(&self, w: &mut World, t: TermId) -> Res<Option<TermId>> {
        if self.ready(w, t) {
            self.filled(w, t).map(Some)
        } else {
            Ok(None)
        }
    }

    /// Compares a type of the declaration with a type of the user, and notes what that says about the parameters.
    pub fn unify(&mut self, w: &mut World, cx: GenericsId, p: TermId, a: TermId) -> Res<bool> {
        self.compared.clear();
        self.unify_part(w, cx, p, a)
    }
    /// The same for a part of the two types. What was found out about the same two parts before still holds.
    fn unify_part(&mut self, w: &mut World, cx: GenericsId, p: TermId, a: TermId) -> Res<bool> {
        if !w.terms.is_tall(p) {
            return self.unify_new(w, cx, p, a);
        }
        if let Some(&known) = self.compared.get(&(p, a)) {
            return Ok(known);
        }
        let are_equal = self.unify_new(w, cx, p, a)?;
        self.compared.insert((p, a), are_equal);
        Ok(are_equal)
    }
    fn unify_new(&mut self, w: &mut World, cx: GenericsId, p: TermId, a: TermId) -> Res<bool> {
        if w.terms.has_error(a) {
            return Ok(true);
        }
        // Equal terms say nothing as long as they have parameters, because those of the two sides are different ones.
        if !w.terms.has_params(p) {
            return w.equal(cx, p, a);
        }
        match (w.terms.get(p), w.terms.get(a)) {
            (Term::Param(i), _) => self.bind(w, i as usize, a),
            (Term::Ref { sym: s, args: x }, Term::Ref { sym: t, args: y }) if s == t => {
                let (x, y) = (List::from(w.terms.list(x)), List::from(w.terms.list(y)));
                self.unify_lists(w, cx, &x, &y)
            }
            (Term::Ref { sym, args }, _) => {
                if self.exact {
                    return Ok(false);
                }
                if w.as_vector(p).is_some() && a.as_scalar().is_some() {
                    // A scalar becomes a vector. Its length is one unless something else says more.
                    let (elem, n) = (w.terms.list(args)[0], w.terms.list(args)[1]);
                    if let Term::Param(i) = w.terms.get(n)
                        && self.found[i as usize].is_none()
                    {
                        let one = w.terms.int(1);
                        self.found[i as usize] = Some(Found {
                            term: one,
                            fixed: false,
                            weak: true,
                        });
                    }
                    return self.unify_part(w, cx, elem, a);
                }
                if let Some(inner) = w.buffer_content(a) {
                    return self.unify_part(w, cx, p, inner);
                }
                // A base of the type may be what is asked for.
                let base = w
                    .facets(cx, a)?
                    .iter()
                    .find(|f| f.scope == sym && f.up > 0)
                    .map(|f| f.args);
                match base {
                    Some(y) => {
                        let (x, y) = (List::from(w.terms.list(args)), List::from(w.terms.list(y)));
                        self.unify_lists(w, cx, &x, &y)
                    }
                    None => Ok(false),
                }
            }
            (Term::Dyn(x), Term::Dyn(y)) => self.unify_part(w, cx, x, y),
            (Term::Dyn(x), _) => self.unify_interface(w, cx, x, a),
            (
                Term::Func {
                    params: x,
                    result: r,
                    ..
                },
                Term::Func {
                    params: y,
                    result: s,
                    ..
                },
            ) => {
                let (x, y) = (List::from(w.terms.list(x)), List::from(w.terms.list(y)));
                Ok(self.unify_lists(w, cx, &x, &y)? && self.unify_part(w, cx, r, s)?)
            }
            // Such as a lambda, which can stand for a function.
            (Term::Func { .. }, Term::Ref { .. }) => match w.type_of_call(a)? {
                Some(a) => self.unify_part(w, cx, p, a),
                None => Ok(false),
            },
            (Term::Mode { pass: x, ty: p }, Term::Mode { pass: y, ty: a }) => {
                Ok(x == y && self.unify_part(w, cx, p, a)?)
            }
            (Term::Norm { signed: x, ty: p }, Term::Norm { signed: y, ty: a }) => {
                Ok(x == y && self.unify_part(w, cx, p, a)?)
            }
            (_, Term::Norm { ty, .. }) => self.unify_part(w, cx, p, ty),
            (Term::Norm { ty, .. }, _) => self.unify_part(w, cx, ty, a),
            (Term::Expand { .. }, Term::Expand { .. }) => self.unify_lists(w, cx, &[p], &[a]),
            (Term::Expand { .. }, Term::Pack(items)) => {
                let y = List::from(w.terms.list(items));
                self.unify_lists(w, cx, &[p], &y)
            }
            (Term::Each { pack: x, out: o }, Term::Each { pack: y, out }) if o == out => {
                self.unify_part(w, cx, x, y)
            }
            (Term::Pack(x), Term::Pack(y)) => {
                let (x, y) = (List::from(w.terms.list(x)), List::from(w.terms.list(y)));
                self.unify_lists(w, cx, &x, &y)
            }
            // The length of `a[N]` is an `int`, whatever type `N` has.
            (
                Term::Calc {
                    op: Calc::Cast,
                    ty: length,
                    args,
                },
                _,
            ) if matches!(w.terms.get(w.terms.list(args)[0]), Term::Param(_)) => {
                let Term::Param(i) = w.terms.get(w.terms.list(args)[0]) else {
                    return Ok(true);
                };
                let ty = w.generics_table[self.generics].params[i as usize].ty;
                if w.terms.has_params(ty) {
                    return Ok(true);
                }
                if let Some(old) = self.found[i as usize].filter(|f| !f.weak) {
                    // Two known lengths differ for good, but one with a parameter in it can still become the other.
                    let old = w.terms.calc(Calc::Cast, length, &[old.term]);
                    let is_known = !w.terms.has_params(old) && !w.terms.has_params(a);
                    if !is_known || old == a || a == TermId::UNSIZED {
                        return Ok(true);
                    }
                }
                // The other length may be the same conversion of a parameter that has this type already.
                if let Term::Calc {
                    op: Calc::Cast,
                    args,
                    ..
                } = w.terms.get(a)
                    && let inner = w.terms.list(args)[0]
                    && let Term::Param(j) = w.terms.get(inner)
                    && let Some(own) = w.generics_table[cx].params.get(j as usize)
                    && own.ty == ty
                {
                    return self.bind(w, i as usize, inner);
                }
                let a = w.terms.calc(Calc::Cast, ty, &[a]);
                self.bind(w, i as usize, a)
            }
            (
                Term::Trim { pack: x, last },
                Term::Trim {
                    pack: y,
                    last: other,
                },
            ) if last == other => self.unify_part(w, cx, x, y),
            // Nothing can be learned from a computed value or an associated type. The result is compared at the end.
            (
                Term::Calc { .. }
                | Term::Proj { .. }
                | Term::Value { .. }
                | Term::End { .. }
                | Term::Trim { .. }
                | Term::Branch { .. }
                | Term::Shape { .. },
                _,
            ) => Ok(true),
            _ => Ok(false),
        }
    }
    fn unify_lists(
        &mut self,
        w: &mut World,
        cx: GenericsId,
        x: &[TermId],
        y: &[TermId],
    ) -> Res<bool> {
        let packs = x
            .iter()
            .filter(|&&p| matches!(w.terms.get(p), Term::Expand { .. }))
            .count();
        // The packs take everything that the other entries leave, each of them the same number.
        let Some(left) = y.len().checked_sub(x.len() - packs) else {
            return Ok(false);
        };
        let each = left.checked_div(packs).unwrap_or(0);
        if each * packs != left {
            return Ok(false);
        }
        let mut y = y;
        let mut are_equal = true;
        for &p in x {
            let (now, rest) = match w.terms.get(p) {
                Term::Expand { .. } => y.split_at(each),
                _ => y.split_at(1),
            };
            y = rest;
            are_equal &= match w.terms.get(p) {
                Term::Expand { pattern, .. } => self.unify_elements(w, cx, pattern, now)?,
                _ => self.unify_part(w, cx, p, now[0])?,
            };
            // The rest counts even after a difference, which a conversion can make up for: an `int3` for a `vector<bool, N>` still says what `N` is.
            if !are_equal && self.exact {
                break;
            }
        }
        Ok(are_equal)
    }
    /// Makes the pattern of an expansion equal to each of these entries.
    fn unify_elements(
        &mut self,
        w: &mut World,
        cx: GenericsId,
        pattern: TermId,
        entries: &[TermId],
    ) -> Res<bool> {
        let mut packs: Map<u32, List<TermId>> = Map::new();
        for &a in entries {
            let (element, over) = match w.terms.get(a) {
                Term::Expand { pattern, over } => (pattern, Some(over)),
                _ => (a, None),
            };
            let mut found = Element::default();
            if !self.unify_element(w, cx, pattern, element, &mut found)? {
                return Ok(false);
            }
            for (&i, &t) in found.packs.iter() {
                let all = packs.get_or_insert_with(i, List::new);
                // What a pattern says about one element holds for as many as it stands for.
                match over {
                    Some(over) => {
                        let t = w.terms.expand(t, over);
                        all.extend(w.terms.entries(t));
                    }
                    None => all.push(t),
                }
            }
        }
        if entries.is_empty() {
            w.terms.any_param(pattern, &mut |n| {
                packs.insert(n, List::new());
                false
            });
        }
        let packs: List<(u32, List<TermId>)> = packs.iter().map(|(&i, l)| (i, l.clone())).collect();
        for (i, items) in packs {
            if !self.is_pack(w, i) {
                continue;
            }
            let pack = w.terms.pack(&items);
            if !self.bind(w, i as usize, pack)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn is_pack(&self, w: &World, i: u32) -> bool {
        w.generics_table[self.generics]
            .params
            .get(i as usize)
            .is_some_and(|p| p.kind.is_pack())
    }
    /// Compares one element with a pattern, and collects what it says about the packs in the pattern.
    fn unify_element(
        &mut self,
        w: &mut World,
        cx: GenericsId,
        p: TermId,
        a: TermId,
        found: &mut Element,
    ) -> Res<bool> {
        if w.terms.is_tall(p) && !found.compared.insert((p, a)) {
            return Ok(true);
        }
        match (w.terms.get(p), w.terms.get(a)) {
            (Term::Each { pack: q, .. }, _) => match w.terms.get(q) {
                Term::Param(i) => Ok(self.add_entry(w, i, a, found)),
                _ => Ok(true),
            },
            (Term::Ref { sym: s, args: x }, Term::Ref { sym: t, args: y }) if s == t => {
                for i in 0..w.terms.list(x).len().min(w.terms.list(y).len()) {
                    let (p, a) = (w.terms.list(x)[i], w.terms.list(y)[i]);
                    if !self.unify_element(w, cx, p, a, found)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            // An element means nothing outside of its expansion.
            _ if w.terms.has_each(a) => Ok(!w.terms.has_params(p) && p == a),
            _ => self.unify_part(w, cx, p, a),
        }
    }
    /// Notes what a pack has at the place of an element. In `P<each T, each T>` that is said twice, and has to be the same.
    fn add_entry(&mut self, w: &mut World, i: u32, a: TermId, found: &mut Element) -> bool {
        let Some(&old) = found.packs.get(&i) else {
            found.packs.insert(i, a);
            return true;
        };
        if w.same_type(old, a) || w.is_proof(old) && w.is_proof(a) {
            return true;
        }
        match (!self.exact).then(|| w.join(old, a)).flatten() {
            Some(both) => {
                found.packs.insert(i, both);
                true
            }
            None => {
                self.conflict.get_or_insert(Unsolved::Conflict(i, old, a));
                false
            }
        }
    }
    /// Finds the interface among those of a type, and compares its arguments.
    fn unify_interface(
        &mut self,
        w: &mut World,
        cx: GenericsId,
        interface: TermId,
        a: TermId,
    ) -> Res<bool> {
        let Term::Ref { sym, .. } = w.terms.get(interface) else {
            return Ok(false);
        };
        let facets = w.facets(cx, a)?;
        for f in facets
            .iter()
            .filter(|f| f.proof.is_some() && f.scope == sym)
        {
            if self.unify_part(w, cx, interface, f.term)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
    fn bind(&mut self, w: &mut World, i: usize, a: TermId) -> Res<bool> {
        let Some(p) = w.generics_table[self.generics].params.get(i).copied() else {
            return Ok(false);
        };
        if p.kind.is_pack() && !w.may_be_pack(a) || !p.kind.is_pack() && w.terms.is_pack_type(a) {
            return Ok(false);
        }
        let new = Found {
            term: a,
            fixed: self.writes || self.exact,
            weak: false,
        };
        let Some(old) = self.found[i] else {
            self.found[i] = Some(new);
            return Ok(true);
        };
        if w.same_type(old.term, a) {
            if new.fixed || old.weak {
                self.found[i] = Some(new);
            }
            return Ok(true);
        }
        if old.weak {
            self.found[i] = Some(new);
            return Ok(true);
        }
        if p.kind.is_proof() {
            // Different proofs of the same fact.
            return Ok(true);
        }
        if self.exact {
            return Ok(false);
        }
        if old.fixed {
            return Ok(!new.fixed);
        }
        let joined = if new.fixed {
            Some(a)
        } else if p.kind == ParamKind::Type {
            w.join(old.term, a)
        } else {
            None
        };
        match joined {
            Some(term) => {
                self.found[i] = Some(Found { term, ..new });
                Ok(true)
            }
            None => {
                self.conflict
                    .get_or_insert(Unsolved::Conflict(i as u32, old.term, a));
                Ok(false)
            }
        }
    }

    /// Finds what is still missing, and the proofs of all constraints.
    pub fn solve(mut self, w: &mut World, cx: GenericsId) -> Res<Result<Solved, Unsolved>> {
        if let Some(c) = self.conflict {
            return Ok(Err(c));
        }
        let n = self.found.len();
        // Constraints may say what a parameter is. Defaults only count when they do not.
        let mut last = false;
        loop {
            let mut progress = false;
            let mut missing = None;
            for i in 0..n {
                let p = w.generics_table[self.generics].params[i];
                if self.found[i].is_some() {
                    continue;
                }
                if p.kind.is_proof() {
                    let before = self.promoted.1;
                    match self.prove(w, cx, i, last)? {
                        Ok(()) => {
                            progress |= self.found[i].is_some() || self.promoted.1 != before;
                        }
                        Err(Unsolved::Missing { param, .. }) => {
                            let (param, _) = missing.unwrap_or((param, true));
                            missing = Some((param, true));
                        }
                        Err(e) => return Ok(Err(e)),
                    }
                } else if last {
                    let term = if self.in_call && p.kind.is_pack() {
                        w.terms.pack(&[])
                    } else if let Some(d) = p.default.filter(|&d| self.ready(w, d)) {
                        self.filled(w, d)?
                    } else {
                        missing.get_or_insert((i as u32, false));
                        continue;
                    };
                    self.found[i] = Some(Found {
                        term,
                        fixed: false,
                        weak: false,
                    });
                    progress = true;
                }
            }
            // What one default or proof says may be what another one waits for.
            match missing {
                _ if progress => {}
                None if last => break,
                Some((param, asked)) if last => return Ok(Err(Unsolved::Missing { param, asked })),
                _ => last = true,
            }
        }
        self.cost += self.cost_of_free_types(w);
        for (p, f) in w.generics_table[self.generics]
            .params
            .iter()
            .zip(&self.found)
        {
            let is_known = f.is_some_and(|f| f.term != TermId::UNSIZED);
            self.cost += LENGTH * (p.kind == ParamKind::Length && is_known) as u32;
        }
        let args: List<TermId> = self
            .found
            .iter()
            .map(|f| f.map_or(TermId::ERROR, |f| f.term))
            .collect();
        let args = w.terms.add_list(&args);
        Ok(Ok(Solved {
            args,
            cost: self.cost,
        }))
    }
    /// What it costs that types can be anything, so that a function with a constraint is preferred to one without.
    fn cost_of_free_types(&self, w: &World) -> u32 {
        let g = &w.generics_table[self.generics];
        let own = g.outer..g.outer + g.own;
        let mut cost = 0;
        for i in own {
            let is_free = g.params[i as usize].kind == ParamKind::Type
                && !g
                    .params
                    .iter()
                    .any(|p| p.kind.is_proof() && w.terms.any_param(p.subject, &mut |n| n == i));
            cost += 20 * is_free as u32;
        }
        cost
    }
    /// Moves number types that only arguments have named on to ones that can do what the function asks for: `sqrt(2)` computes with a `float`.
    ///
    /// Each constraint names the closest type that would do for it, and the parameter takes the higher one of that and its own.
    /// So a type never moves back, and this ends.
    /// The order of the steps is that of upstream, because a constraint counts each time it is asked in vain, and the costs decide between overloads.
    ///
    /// Tells whether a type has changed. Then nothing is proved any more.
    fn promote(&mut self, w: &mut World, cx: GenericsId) -> Res<Result<bool, Unsolved>> {
        // What has to be equal stays as it is. Only a default can still move on.
        if self.exact && self.found.iter().flatten().all(|f| f.fixed) {
            return Ok(Ok(false));
        }
        // What belongs to the owner of the declaration is settled.
        let own = w.generics_table[self.generics].outer as usize..self.found.len();
        let mut asked = List::new();
        for i in own.clone() {
            let p = w.generics_table[self.generics].params[i];
            if matches!(p.kind, ParamKind::Conforms { .. })
                && let Term::Param(k) = w.terms.get(p.subject)
                && self.ready(w, p.subject)
                && self.ready(w, p.ty)
            {
                asked.push((p, k as usize));
            }
        }
        let mut steps: List<Step> = (0..asked.len()).map(Step::Ask).collect();
        let mut holds: List<bool> = asked.iter().map(|_| false).collect();
        let mut waits: List<bool> = asked.iter().map(|_| true).collect();
        let (mut next, mut cost, mut moved) = (0, 0, false);
        // What an argument itself lacks says more to its author than what a type lacks that nobody has written.
        let (mut lack, mut stays) = (None, None);
        while let Some(&step) = steps.get(next) {
            next += 1;
            let changed = match step {
                Step::Ask(n) => {
                    waits[n] = false;
                    if holds[n] {
                        continue;
                    }
                    let (p, k) = asked[n];
                    let is_optional = p.kind == (ParamKind::Conforms { optional: true });
                    let is = self.filled(w, p.subject)?;
                    let interface = self.filled(w, p.ty)?;
                    if w.find_proof(cx, is, interface)?.is_none() {
                        let open = self.found[k].filter(|f| !f.fixed);
                        let better = match open.and_then(|f| f.term.as_scalar()) {
                            Some(s) => w.promote(cx, s, interface)?,
                            None => None,
                        };
                        if let Some((to, more)) = better {
                            cost += more;
                            if !is_optional {
                                lack.get_or_insert(Unsolved::Proof(is, interface));
                            }
                            stays.get_or_insert(Unsolved::NoStep(is, to, interface));
                            steps.push(Step::Take(k, to));
                            continue;
                        }
                        if !is_optional {
                            return Ok(Err(lack.unwrap_or(Unsolved::Proof(is, interface))));
                        }
                    }
                    holds[n] = true;
                    None
                }
                Step::Take(k, to) => {
                    let is = self.found[k].map_or(TermId::ERROR, |f| f.term);
                    let Some(term) = w.join(is, to) else {
                        return Ok(Err(Unsolved::Conflict(k as u32, is, to)));
                    };
                    if term == is {
                        continue;
                    }
                    self.found[k] = Some(Found {
                        term,
                        fixed: false,
                        weak: false,
                    });
                    moved = true;
                    Some(k as u32)
                }
            };
            for (n, (p, _)) in asked.iter().enumerate() {
                let is_about = |t, k| w.terms.any_param(t, &mut |x| x == k);
                if changed.is_some_and(|k| is_about(p.subject, k) || is_about(p.ty, k)) {
                    holds[n] = false;
                }
                if !holds[n] && !waits[n] {
                    waits[n] = true;
                    steps.push(Step::Ask(n));
                }
            }
        }
        if holds.contains(&false) {
            return Ok(stays.map_or(Ok(false), Err));
        }
        if moved {
            self.promoted = (self.promoted.0 + cost, self.promoted.1 + 1);
            // The proofs so far count again when they are found again.
            self.cost = self.promoted.0;
            for i in own {
                if w.generics_table[self.generics].params[i].kind.is_proof() {
                    self.found[i] = None;
                }
            }
        }
        Ok(Ok(moved))
    }
    /// Finds the proof for a constraint. When `last` is not set, a constraint that cannot be decided yet is left for later.
    pub(crate) fn prove(
        &mut self,
        w: &mut World,
        cx: GenericsId,
        i: usize,
        last: bool,
    ) -> Res<Result<(), Unsolved>> {
        let p = w.generics_table[self.generics].params[i];
        let mut set = |term| {
            self.found[i] = Some(Found {
                term,
                fixed: true,
                weak: false,
            });
        };
        if w.terms.has_error(p.ty) || w.terms.has_error(p.subject) {
            set(TermId::ERROR);
            return Ok(Ok(()));
        }
        if !self.ready(w, p.subject) && !matches!(p.kind, ParamKind::Equal { .. }) {
            return Ok(match last {
                false => Ok(()),
                true => Err(self.first_missing(w, p.subject)),
            });
        }
        match p.kind {
            ParamKind::Conforms { optional } => {
                let subject = self.filled(w, p.subject)?;
                if !self.ready(w, p.ty) {
                    self.unify_interface(w, cx, p.ty, subject)?;
                    if !self.ready(w, p.ty) {
                        return Ok(match last {
                            false => Ok(()),
                            true => Err(self.first_missing(w, p.ty)),
                        });
                    }
                }
                let interface = self.filled(w, p.ty)?;
                let proof = w.find_proof(cx, subject, interface)?;
                if proof.is_none() {
                    match self.promote(w, cx)? {
                        Ok(false) => {}
                        Ok(true) => return Ok(Ok(())),
                        Err(e) => return Ok(Err(e)),
                    }
                }
                match proof {
                    Some(t) => {
                        self.cost += steps_up(w, t);
                        self.found[i] = Some(Found {
                            term: t,
                            fixed: true,
                            weak: false,
                        });
                        Ok(Ok(()))
                    }
                    None if optional => {
                        // The caller may know no more than this function: whether the constraint holds is still open.
                        let same = w.optional_promise(cx, subject, interface)?;
                        let term = match same {
                            Some(j) => w.terms.param(j),
                            None => TermId::NONE,
                        };
                        self.cost += UNFULFILLED;
                        self.found[i] = Some(Found {
                            term,
                            fixed: true,
                            weak: false,
                        });
                        Ok(Ok(()))
                    }
                    None => Ok(Err(Unsolved::Proof(subject, interface))),
                }
            }
            ParamKind::Equal { optional } => {
                let (x, y) = (self.ready(w, p.subject), self.ready(w, p.ty));
                match (x, y) {
                    (true, false) => {
                        let a = self.filled(w, p.subject)?;
                        self.unify(w, cx, p.ty, a)?;
                    }
                    (false, true) => {
                        let a = self.filled(w, p.ty)?;
                        self.unify(w, cx, p.subject, a)?;
                    }
                    _ => {}
                }
                if !self.ready(w, p.subject) || !self.ready(w, p.ty) {
                    return Ok(match last {
                        false => Ok(()),
                        true => Err(self.first_missing(w, p.ty)),
                    });
                }
                let (a, b) = (self.filled(w, p.subject)?, self.filled(w, p.ty)?);
                let mut is_equal = true;
                for (a, b) in w.pairs(a, b) {
                    is_equal &= w.equal(cx, a, b)?;
                    if !is_equal && !optional {
                        return Ok(Err(Unsolved::NotEqual(i as u32, a, b)));
                    }
                }
                if !is_equal {
                    self.cost += UNFULFILLED;
                }
                self.found[i] = Some(Found {
                    term: if is_equal { TermId::REFL } else { TermId::NONE },
                    fixed: true,
                    weak: false,
                });
                Ok(Ok(()))
            }
            ParamKind::NonEmpty | ParamKind::Count => {
                if !self.ready(w, p.ty) {
                    return Ok(match last {
                        false => Ok(()),
                        true => Err(self.first_missing(w, p.ty)),
                    });
                }
                let (pack, size) = (self.filled(w, p.subject)?, self.filled(w, p.ty)?);
                let r = w.check_size(cx, p.kind, pack, size)?;
                if r.is_ok() {
                    self.found[i] = Some(Found {
                        term: TermId::REFL,
                        fixed: true,
                        weak: false,
                    });
                }
                Ok(r)
            }
            ParamKind::Convert { implicit } => {
                if !self.ready(w, p.ty) {
                    return Ok(match last {
                        false => Ok(()),
                        true => Err(self.first_missing(w, p.ty)),
                    });
                }
                let (to, from) = (self.filled(w, p.subject)?, self.filled(w, p.ty)?);
                for (to, from) in w.pairs(to, from) {
                    let mut fx = Fx::for_types(w, cx);
                    if fx.conversion_cost(from, to, implicit)?.is_none() {
                        let is_possible =
                            implicit && fx.conversion_cost(from, to, false)?.is_some();
                        return Ok(Err(match is_possible {
                            true => Unsolved::OnlyExplicit(i as u32, to, from),
                            false => Unsolved::NoConversion(i as u32, to, from),
                        }));
                    }
                }
                self.found[i] = Some(Found {
                    term: TermId::REFL,
                    fixed: true,
                    weak: false,
                });
                Ok(Ok(()))
            }
            ParamKind::Derivable => {
                if !self.ready(w, p.subject) {
                    return Ok(match last {
                        false => Ok(()),
                        true => Err(self.first_missing(w, p.subject)),
                    });
                }
                let t = self.filled(w, p.subject)?;
                let known = &w.generics_table[cx].params;
                let is_promised = known.iter().any(|k| k.kind == p.kind && k.subject == t);
                if !is_promised && !matches!(w.terms.get(t), Term::Func { .. }) {
                    return Ok(Err(Unsolved::NotDerivable(i as u32, t)));
                }
                self.found[i] = Some(Found {
                    term: TermId::REFL,
                    fixed: true,
                    weak: false,
                });
                Ok(Ok(()))
            }
            _ => Ok(Ok(())),
        }
    }
    fn first_missing(&self, w: &World, t: TermId) -> Unsolved {
        let mut first = 0;
        w.terms.any_param(t, &mut |n| {
            first = n;
            self.found.get(n as usize).is_none_or(|f| f.is_none())
        });
        Unsolved::Missing {
            param: first,
            asked: true,
        }
    }
}

impl World {
    /// The type that two arguments for one parameter can both become.
    pub(crate) fn join(&mut self, a: TermId, b: TermId) -> Option<TermId> {
        if a == b {
            return Some(a);
        }
        if let (Some(to_a), Some(to_b)) = (number_cost(b, a), number_cost(a, b)) {
            return if to_a > to_b {
                Some(b)
            } else if to_b > to_a {
                Some(a)
            } else if a == TermId::BOOL {
                Some(b)
            } else if b == TermId::BOOL {
                Some(a)
            } else {
                None
            };
        }
        // Next to a number, an enum counts as the type that stores it.
        for (e, other) in [(a, b), (b, a)] {
            if let Some(e) = self.is_enum(e)
                && other.as_scalar().is_some()
                && let Ok(tag) = self.tag_type(e)
            {
                return self.join(tag, other);
            }
        }
        match (self.as_vector(a), self.as_vector(b)) {
            (Some((x, n)), Some((y, m))) if n == m => {
                let e = self.join(x, y)?;
                Some(self.vector(e, n))
            }
            (Some((x, n)), None) if b.as_scalar().is_some() => {
                let e = self.join(x, b)?;
                Some(self.vector(e, n))
            }
            (None, Some((y, n))) if a.as_scalar().is_some() => {
                let e = self.join(a, y)?;
                Some(self.vector(e, n))
            }
            _ => None,
        }
    }
    /// The number type that conforms and that `s` becomes at the lowest cost, if it can keep the value.
    ///
    /// A `float` never becomes an integer here, because the function would silently compute with another number.
    fn promote(
        &mut self,
        cx: GenericsId,
        s: Scalar,
        interface: TermId,
    ) -> Res<Option<(TermId, u32)>> {
        let mut best: Option<(TermId, u32)> = None;
        for t in Scalar::ALL {
            let cost = scalar_cost(s, t);
            if t == s || cost >= LOSSY || best.is_some_and(|(_, c)| c <= cost) {
                continue;
            }
            let ty = TermId::scalar(t);
            if self.find_proof(cx, ty, interface)?.is_some() {
                best = Some((ty, cost));
            }
        }
        Ok(best)
    }
}

/// How many interfaces lie between the one that something conforms to by itself and the one that a proof is about.
/// A function whose constraint is nearer goes first.
fn steps_up(w: &World, mut proof: TermId) -> u32 {
    let mut steps = 0;
    while let Term::Proj { witness, req, .. } = w.terms.get(proof)
        && w.kind(req) == Kind::Base
    {
        steps += 1;
        proof = witness;
    }
    steps
}

/// What an implicit conversion between two number types costs, if they are such types.
///
/// As upstream has it, an address has more than 32 bits and fewer than 64, so that no conversion counts as safe that is not safe everywhere.
pub(crate) fn number_cost(from: TermId, to: TermId) -> Option<u32> {
    let (f, t) = (from.as_scalar()?, to.as_scalar()?);
    if from == to || !from.is_address_number() && !to.is_address_number() {
        return Some(scalar_cost(f, t));
    }
    let size = |n: TermId, s: Scalar| match n.is_address_number() {
        true => 48,
        false => s.bits(),
    };
    let (small, large) = (size(from, f), size(to, t));
    Some(match () {
        _ if f.is_float() || t.is_float() => scalar_cost(f, t),
        _ if f.is_signed() == t.is_signed() && large > small => 150,
        _ if f.is_signed() && !t.is_signed() && large >= small => 250,
        _ => 900,
    })
}

/// What an implicit conversion between numbers costs. The amounts are those of upstream, because they decide between overloads.
pub(crate) fn scalar_cost(from: Scalar, to: Scalar) -> u32 {
    // `bool` counts as an unsigned integer of one bit.
    let bits = |s: Scalar| if s == Scalar::Bool { 1 } else { s.bits() };
    let (f, t) = (bits(from), bits(to));
    let same_kind = from.is_float() == to.is_float() && from.is_signed() == to.is_signed();
    match (from, to) {
        _ if from == to => 0,
        _ if same_kind => {
            if t > f {
                150
            } else {
                900
            }
        }
        (Scalar::Bool, Scalar::I32) => 120,
        (_, to) if to.is_signed() && !from.is_float() => match t.cmp(&f) {
            core::cmp::Ordering::Greater => 200,
            core::cmp::Ordering::Equal => 300,
            core::cmp::Ordering::Less => 900,
        },
        (from, _) if from.is_signed() && !to.is_float() && t >= f => 250,
        (from, Scalar::F16) if from.is_int() => 500,
        (from, to) if from.is_int() && to.is_float() => 400,
        _ => 900,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_conversions_cost_what_they_cost_upstream() {
        use Scalar::*;
        // The rows are the sources, in the order of the columns.
        let order = [Bool, I8, I16, I32, I64, F16, F32, F64, U8, U16, U32, U64];
        let table: [[u32; 12]; 12] = [
            [0, 200, 200, 120, 200, 900, 900, 900, 150, 150, 150, 150],
            [900, 0, 150, 150, 150, 500, 400, 400, 250, 250, 250, 250],
            [900, 900, 0, 150, 150, 500, 400, 400, 900, 250, 250, 250],
            [900, 900, 900, 0, 150, 500, 400, 400, 900, 900, 250, 250],
            [900, 900, 900, 900, 0, 500, 400, 400, 900, 900, 900, 250],
            [900, 900, 900, 900, 900, 0, 150, 150, 900, 900, 900, 900],
            [900, 900, 900, 900, 900, 900, 0, 150, 900, 900, 900, 900],
            [900, 900, 900, 900, 900, 900, 900, 0, 900, 900, 900, 900],
            [900, 300, 200, 200, 200, 500, 400, 400, 0, 150, 150, 150],
            [900, 900, 300, 200, 200, 500, 400, 400, 900, 0, 150, 150],
            [900, 900, 900, 300, 200, 500, 400, 400, 900, 900, 0, 150],
            [900, 900, 900, 900, 300, 500, 400, 400, 900, 900, 900, 0],
        ];
        for (i, &from) in order.iter().enumerate() {
            for (j, &to) in order.iter().enumerate() {
                assert_eq!(scalar_cost(from, to), table[i][j], "{from:?} to {to:?}");
            }
        }
    }
}
