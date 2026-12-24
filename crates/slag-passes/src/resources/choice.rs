//! Resources that a program chooses while it runs.
//!
//! No target can keep such a choice in a variable, and most have no values that are resources at all.
//! So the choice becomes a number, the selector, and an instruction that uses the resource runs behind a branch on it, once for each resource that it can be.
//! Only ordinary results meet again after the branch. A resource that is not chosen is never touched.
//!
//! Two resources in the same array are no choice in this sense, because an index tells them apart.
//! [`meeting`](super::meeting) finds out where a choice is made and which resources it decides about.

use super::meeting::WAYS;
use super::*;

/// The copies of a call with one resource each. When there would be more, the function gets the selectors and branches itself.
const CALLS: usize = 16;
/// The combinations of resources for which one instruction may be copied.
const COPIES: usize = WAYS;

/// The choices among these values in the order in which they appear, each with the number of its possibilities.
pub(super) fn choices_in(all: &[Origin]) -> List<(ChoiceId, usize)> {
    let mut found: List<(ChoiceId, usize)> = List::new();
    let mut open: List<&Origin> = all.iter().rev().collect();
    while let Some(o) = open.pop() {
        match o {
            Origin::Parts(p) => open.extend(p.iter().rev()),
            Origin::Choice(id, of) if found.iter().all(|(other, _)| other != id) => {
                found.push((*id, of.len()));
            }
            _ => {}
        }
    }
    found
}

/// The same origins with choices that are numbered from 0, so that calls with the same choices share a copy of the function.
pub(super) fn renumbered(all: &[Origin]) -> List<Origin> {
    fn one(o: &Origin, ids: &[(ChoiceId, usize)]) -> Origin {
        match o {
            Origin::Parts(p) => Origin::Parts(p.iter().map(|o| one(o, ids)).collect()),
            Origin::Choice(id, of) => {
                let k = ids.iter().position(|(other, _)| other == id);
                let k = k.expect("every choice has been found");
                Origin::Choice(ChoiceId(k as u32), of.clone())
            }
            o => o.clone(),
        }
    }
    let ids = choices_in(all);
    all.iter().map(|o| one(o, &ids)).collect()
}

/// How many indices a value with this origin needs, and whether it needs an address of the device.
fn slots(o: &Origin) -> (usize, bool) {
    match o {
        Origin::Place(_, s) => (s.iter().filter(|s| s.index().is_some()).count(), false),
        Origin::Address => (0, true),
        Origin::Choice(_, of) => of.iter().map(slots).fold((0, false), |(n, a), (m, b)| {
            // Only one of the resources is there at a time, so they share the numbers.
            (n.max(m), a || b)
        }),
        _ => (0, false),
    }
}

/// The type of a selector. With two possibilities it is `true` for the first one, like the condition of the choice in most programs.
fn selector_type(t: T, ways: usize) -> TypeId {
    match ways {
        2 => Facts::<Mono>::bool_ty(t),
        _ => Facts::<Mono>::uint_ty(t),
    }
}

/// The types of the numbers that values with these origins need at run time: the selectors, the data, and the indices into arrays of resources.
pub(super) fn number_types(t: T, all: &[Origin], tys: &[TypeId]) -> List<TypeId> {
    let mut out = List::new();
    for (_, ways) in choices_in(all) {
        out.push(selector_type(t, ways));
    }
    for (o, &ty) in all.iter().zip(tys) {
        types_of_one(t, o, ty, &mut out);
    }
    out
}

fn types_of_one(t: T, o: &Origin, ty: TypeId, out: &mut List<TypeId>) {
    match o {
        Origin::Nothing | Origin::Several => {}
        Origin::Data | Origin::Made(_) => out.push(ty),
        Origin::Place(..) | Origin::Address | Origin::Choice(..) => {
            let (indices, has_address) = slots(o);
            let uint = Facts::<Mono>::uint_ty(t);
            out.extend((0..indices).map(|_| uint));
            if has_address {
                out.push(t.types.vector(Scalar::U32, 2));
            }
        }
        Origin::Parts(p) => {
            let tys = parts_of(t, ty);
            for (o, ty) in p.iter().zip(tys) {
                types_of_one(t, o, ty, out);
            }
        }
    }
}

/// Puts values together from their numbers. Indices that may be different ones for each thread are added to `differing`.
pub(super) fn values_of(
    all: &[Origin],
    mut given: impl Iterator<Item = Val>,
    differing: &mut Set<Val>,
) -> List<Part> {
    let mut selectors = Map::new();
    for (id, _) in choices_in(all) {
        selectors.insert(id, given.next().expect("every choice has a selector"));
    }
    let given = &mut given;
    let parts = all
        .iter()
        .map(|o| value_of(o, given, &selectors, differing));
    parts.collect()
}

fn value_of(
    o: &Origin,
    given: &mut impl Iterator<Item = Val>,
    selectors: &Map<ChoiceId, Val>,
    differing: &mut Set<Val>,
) -> Part {
    match o {
        Origin::Nothing | Origin::Several => Part::Nothing,
        Origin::Data => Part::Data(given.next().expect("data is a number")),
        Origin::Made(_) => Part::Made(given.next().expect("the value itself is there")),
        Origin::Parts(p) => {
            let parts = p.iter().map(|o| value_of(o, given, selectors, differing));
            Part::Parts(parts.collect())
        }
        Origin::Place(..) | Origin::Address | Origin::Choice(..) => {
            let (n, has_address) = slots(o);
            let indices: List<Val> = given.take(n).collect();
            let address = has_address.then(|| given.next().expect("the address is there"));
            let mut place = |o: &Origin| match o {
                Origin::Place(g, steps) => {
                    let mut indices = indices.iter();
                    let steps = steps.iter().map(|s| {
                        s.with(|differs| {
                            let v = *indices.next().expect("every step has its index");
                            if differs && !v.is_const() {
                                differing.insert(v);
                            }
                            v
                        })
                    });
                    Part::Place(*g, steps.collect())
                }
                Origin::Address => Part::Address(address.expect("the address is there")),
                _ => Part::Nothing,
            };
            match o {
                Origin::Choice(id, of) => {
                    Part::Choice(*id, selectors[id], of.iter().map(place).collect())
                }
                o => place(o),
            }
        }
    }
}

/// The selector of a choice, if something in the values depends on it.
fn selector_in(all: &[Part], wanted: ChoiceId) -> Option<Val> {
    let mut open: List<&Part> = all.iter().collect();
    while let Some(p) = open.pop() {
        match p {
            Part::Choice(id, v, _) if *id == wanted => return Some(*v),
            Part::Parts(p) => open.extend(p),
            _ => {}
        }
    }
    None
}

/// What decides an instruction about one choice.
pub(super) struct Fork {
    choice: ChoiceId,
    selector: Val,
    /// How many possibilities the selector has.
    ways: usize,
    /// The possibilities that mean the same resources here. The first of them says the most.
    arms: List<Arm>,
}

struct Arm {
    ways: List<usize>,
    /// Nothing has ever been set there.
    is_unset: bool,
}

/// Whether the first says everything that the second does.
fn covers(a: &[&Part], b: &[&Part]) -> bool {
    let mut both = a.iter().zip(b);
    both.all(|(a, b)| a == b || **b == Part::Nothing)
}

/// How the possibilities of the choices on which these values depend differ from each other.
fn forks(parts: &[Part]) -> List<Fork> {
    let mut found: List<(ChoiceId, Val, List<&List<Part>>)> = List::new();
    let mut open: List<&Part> = parts.iter().rev().collect();
    while let Some(p) = open.pop() {
        match p {
            Part::Parts(p) => open.extend(p.iter().rev()),
            Part::Choice(id, v, of) => match found.iter_mut().find(|(other, ..)| other == id) {
                Some((_, _, all)) => all.push(of),
                None => found.push((*id, *v, List::from([of]))),
            },
            _ => {}
        }
    }
    let mut out = List::new();
    for (choice, selector, all) in found {
        let ways = all[0].len();
        let row = |k: usize| -> List<&Part> { all.iter().map(|of| &of[k]).collect() };
        let mut arms: List<Arm> = List::new();
        for k in 0..ways {
            let new = row(k);
            let mut old = arms.iter_mut();
            if let Some(a) = old.find(|a| covers(&row(a.ways[0]), &new)) {
                a.ways.push(k);
                continue;
            }
            let is_unset = new.contains(&&Part::Nothing);
            let mut old = arms.iter_mut();
            if let Some(a) = old.find(|a| covers(&new, &row(a.ways[0]))) {
                a.ways.insert(0, k);
                a.is_unset = is_unset;
                continue;
            }
            let ways = List::from([k]);
            arms.push(Arm { ways, is_unset });
        }
        out.push(Fork {
            choice,
            selector,
            ways,
            arms,
        });
    }
    out
}

/// How often an instruction is written that depends on these choices.
fn copies(forks: &[Fork]) -> usize {
    let each = forks.iter().map(|f| f.arms.len());
    each.fold(1, usize::saturating_mul)
}

impl Rewrite<'_, '_, '_> {
    fn chosen_way(&self, id: ChoiceId) -> Option<usize> {
        let mut all = self.chosen.iter();
        all.find(|(other, _)| *other == id).map(|(_, k)| *k)
    }
    /// What is left of a value where the program has already branched on some choices.
    pub(super) fn narrowed(&self, p: Part) -> Part {
        if self.chosen.is_empty() {
            return p;
        }
        match p {
            Part::Choice(id, v, of) => match self.chosen_way(id) {
                Some(k) => of[k].clone(),
                None => Part::Choice(id, v, of),
            },
            Part::Parts(p) => Part::Parts(p.into_iter().map(|p| self.narrowed(p)).collect()),
            p => p,
        }
    }
    /// The same for what is known before the program runs.
    pub(super) fn narrowed_origin(&self, o: Origin) -> Origin {
        if self.chosen.is_empty() {
            return o;
        }
        match o {
            Origin::Choice(id, of) => match self.chosen_way(id) {
                Some(k) => of[k].clone(),
                None => Origin::Choice(id, of),
            },
            Origin::Parts(p) => {
                let parts = p.into_iter().map(|o| self.narrowed_origin(o));
                Origin::Parts(parts.collect())
            }
            o => o,
        }
    }

    // Numbers.

    /// The value that belongs to the possibility which a selector has. Where nothing has been set, any will do.
    fn pick(&mut self, c: C, selector: Val, of: &[Option<Val>], ty: TypeId) -> Val {
        let mut set = of.iter().flatten().rev().copied();
        let Some(last) = set.next() else {
            return Facts::<Mono>::undef(self.t, ty);
        };
        if set.all(|v| v == last) {
            return last;
        }
        if let &[Some(a), Some(b)] = of {
            return reduce::val(self.t, &mut c.out, Op::Select, 0, &[selector, a, b], ty);
        }
        let mut out = last;
        let bool_ = Facts::<Mono>::bool_ty(self.t);
        for (k, v) in of.iter().enumerate().rev() {
            if let Some(v) = v.filter(|v| *v != out) {
                let k = self.uint(k as u32);
                let is = c.out.val(Op::Eq, 0, &[selector, k], bool_);
                out = reduce::val(self.t, &mut c.out, Op::Select, 0, &[is, v, out], ty);
            }
        }
        out
    }
    /// The number that stands for a possibility.
    fn selector(&mut self, k: usize, ways: usize) -> Val {
        match ways {
            2 => {
                let first = Const::Scalar(Scalar::Bool, (k == 0) as u64);
                Val::constant(self.t.consts.add(first))
            }
            _ => self.uint(k as u32),
        }
    }
    /// An index or address of a value, given how to find it in a value that is no choice.
    fn slot(&mut self, c: C, p: &Part, ty: TypeId, find: &dyn Fn(&Part) -> Option<Val>) -> Val {
        match p {
            Part::Choice(_, selector, of) => {
                let all: List<Option<Val>> = of.iter().map(find).collect();
                self.pick(c, *selector, &all, ty)
            }
            p => find(p).unwrap_or_else(|| Facts::<Mono>::undef(self.t, ty)),
        }
    }
    /// The numbers of a value, as [`values_of`] wants them for this origin.
    fn numbers(&mut self, c: C, p: Part, o: &Origin, ty: TypeId, out: &mut List<Val>) {
        match (o, p) {
            (Origin::Nothing | Origin::Several, _) => {}
            (Origin::Data, p) => out.push(self.data(c, p, ty)),
            (Origin::Made(_), Part::Made(v)) => out.push(v),
            (Origin::Made(_), _) => out.push(Facts::<Mono>::undef(self.t, ty)),
            (Origin::Place(..) | Origin::Address | Origin::Choice(..), p) => {
                let (indices, has_address) = slots(o);
                let uint = self.uint_ty();
                for k in 0..indices {
                    let find = |p: &Part| match p {
                        Part::Place(_, s) => s.iter().filter_map(Step::index).nth(k).copied(),
                        _ => None,
                    };
                    let v = self.slot(c, &p, uint, &find);
                    out.push(without_promise(c, v));
                }
                if has_address {
                    let find = |p: &Part| match p {
                        Part::Address(v) => Some(*v),
                        _ => None,
                    };
                    let ty = self.t.types.vector(Scalar::U32, 2);
                    let v = self.slot(c, &p, ty, &find);
                    out.push(v);
                }
            }
            (Origin::Parts(o), p) => {
                let p = self.spread(c, &p, ty);
                let tys = parts_of(self.t, ty);
                for (k, (o, ty)) in o.iter().zip(tys).enumerate() {
                    let part = match &p {
                        Part::Parts(p) => p[k].clone(),
                        _ => Part::Nothing,
                    };
                    self.numbers(c, part, o, ty, out);
                }
            }
        }
    }
    /// What values pass on to a point where ways join.
    pub(super) fn numbers_at(
        &mut self,
        c: C,
        at: Point,
        given: &[(Part, Origin)],
        to: &[Origin],
        tys: &[TypeId],
    ) -> List<Val> {
        let mut out = List::new();
        let made = choices_in(to);
        if !made.is_empty() {
            let from: List<Origin> = given.iter().map(|(_, o)| o.clone()).collect();
            let parts: List<Part> = given.iter().map(|(p, _)| p.clone()).collect();
            for (id, n) in made {
                let (by, ways) = self.meetings.ways(self.t, at, tys, &from, id);
                let by = by.and_then(|by| selector_in(&parts, by));
                let is_same = |(k, w): (usize, &Option<usize>)| w.is_none_or(|w| w == k);
                if let Some(by) = by
                    && ways.len() == n
                    && ways.iter().enumerate().all(is_same)
                {
                    out.push(by);
                    continue;
                }
                let mut all = List::new();
                for &w in &ways {
                    all.push(w.map(|w| self.selector(w, n)));
                }
                // A choice that follows another one mostly adds its own resources before those that it already found.
                let first = ways.first().copied().flatten().unwrap_or(0);
                let is_moved = |(k, w): (usize, &Option<usize>)| *w == Some(first + k);
                let new = match by {
                    Some(by) if ways.len() > 2 && ways.iter().enumerate().all(is_moved) => {
                        let (first, uint) = (self.uint(first as u32), self.uint_ty());
                        reduce::val(self.t, &mut c.out, Op::Add, 0, &[by, first], uint)
                    }
                    Some(by) if ways.iter().any(Option::is_some) => {
                        let ty = selector_type(self.t, n);
                        self.pick(c, by, &all, ty)
                    }
                    // Where nothing has been set, the first one is as good as any other.
                    // An undefined number would leave open what the branch does, and some targets do not allow that.
                    _ => all[0].unwrap_or_else(|| self.selector(0, n)),
                };
                out.push(new);
            }
        }
        for (((p, _), o), &ty) in given.iter().zip(to).zip(tys) {
            self.numbers(c, p.clone(), o, ty, &mut out);
        }
        out
    }
    /// The numbers for a copy of a function that knows these choices under other names.
    pub(super) fn numbers_for_call(
        &mut self,
        c: C,
        given: &[(Part, Origin)],
        tys: &[TypeId],
    ) -> List<Val> {
        let from: List<Origin> = given.iter().map(|(_, o)| o.clone()).collect();
        let parts: List<Part> = given.iter().map(|(p, _)| p.clone()).collect();
        let mut out = List::new();
        for (id, n) in choices_in(&from) {
            let first = self.selector(0, n);
            out.push(selector_in(&parts, id).unwrap_or(first));
        }
        for ((p, o), &ty) in given.iter().zip(tys) {
            self.numbers(c, p.clone(), o, ty, &mut out);
        }
        out
    }
    /// The value that belongs to the first condition that holds, or the last one if none does.
    pub(super) fn decide(
        &mut self,
        c: C,
        at: Point,
        conditions: &[Val],
        options: List<(Part, Origin)>,
        ty: TypeId,
    ) -> Part {
        let to = self.meetings.origins(at);
        let mut out: Option<List<Val>> = None;
        for (k, option) in options.into_iter().enumerate().rev() {
            let new = self.numbers_at(c, at, &[option], &to, &[ty]);
            out = Some(match out {
                None => new,
                Some(old) => {
                    let mut all = List::new();
                    for (new, old) in new.into_iter().zip(old) {
                        let ty = Facts::<Mono>::ty_of(self.t, &c.out, new);
                        let args = [conditions[k], new, old];
                        all.push(reduce::val(self.t, &mut c.out, Op::Select, 0, &args, ty));
                    }
                    all
                }
            });
        }
        let given = out.unwrap_or_default().into_iter();
        let all = values_of(&to, given, &mut self.differing);
        all.into_iter().next().unwrap_or(Part::Nothing)
    }
    /// Whether an index is each of the first numbers but the last, which needs no question.
    pub(super) fn questions(&mut self, c: C, index: Val, n: usize) -> List<Val> {
        let ty = Facts::<Mono>::ty_of(self.t, &c.out, index);
        let bool_ = Facts::<Mono>::bool_ty(self.t);
        let mut out = List::new();
        for k in 0..n {
            let k = self.uint(k as u32);
            let k = reduce::val(self.t, &mut c.out, Op::Cast, 0, &[k], ty);
            out.push(c.out.val(Op::Eq, 0, &[index, k], bool_));
        }
        out
    }

    // Branches.

    /// Whether something in a value of the old body depends on a choice.
    fn is_chosen(&self, v: Val) -> bool {
        fn has_choice(p: &Part) -> bool {
            match p {
                Part::Choice(..) => true,
                Part::Parts(p) => p.iter().any(has_choice),
                _ => false,
            }
        }
        let part = v.as_value().and_then(|v| self.parts[v].as_ref());
        part.is_some_and(has_choice)
    }
    /// Runs code for each group of possibilities behind a branch of its own, and gives the results.
    fn branch(
        &mut self,
        c: C,
        fork: &Fork,
        results: &[TypeId],
        each: &mut dyn FnMut(&mut Self, C, &Arm) -> List<Val>,
    ) -> List<Val> {
        if let [arm] = &fork.arms[..] {
            return each(self, c, arm);
        }
        let new = if fork.ways == 2 {
            c.out.begin(Op::If, 0, &[fork.selector], 2, results)
        } else {
            let mut cases: List<List<Val>> = List::new();
            for arm in &fork.arms {
                let mut values = List::new();
                for &k in &arm.ways {
                    values.push(self.uint(k as u32));
                }
                cases.push(values);
            }
            // The selector has no other values, and this says so.
            let last = cases.len() - 1;
            let cases = cases.iter().enumerate().map(|(k, v)| match k == last {
                true => (&[][..], true),
                false => (&v[..], false),
            });
            let cases: List<(&[Val], bool)> = cases.collect();
            c.out.begin_switch(fork.selector, &cases, results)
        };
        for (k, arm) in fork.arms.iter().enumerate() {
            c.out.open(new, k, &[]);
            let vals = each(self, c, arm);
            c.out.jump(Op::Break, new, &vals);
            c.out.close();
        }
        c.out.results(new).iter().map(Val::value).collect()
    }
    /// Copies an instruction for each resource that the program may have chosen for it.
    ///
    /// Gives `false` if it does not depend on a choice.
    pub(super) fn dispatch(&mut self, c: C, id: InstId) -> bool {
        let src = c.src;
        // Most programs choose nothing, and this is asked for each of their instructions that uses a resource.
        if !src.args(id).iter().any(|a| self.is_chosen(*a)) {
            return false;
        }
        let i = src.insts[id];
        let mut parts = List::new();
        for &a in src.args(id) {
            parts.extend(self.operand(c, &i, a));
        }
        let forks = forks(&parts);
        let Some(fork) = forks.first() else {
            return false;
        };
        let n = copies(&forks);
        if i.op == Op::Call && n > CALLS {
            return false;
        }
        let results: List<TypeId> = i.results.iter().map(|v| self.ty(src.values[v])).collect();
        let is_address = |ty: &TypeId| matches!(self.t.types.get(*ty), Type::Ptr { space, .. } if space != Space::Device);
        if n > COPIES || results.iter().any(is_address) {
            match n > COPIES {
                true => self.report_copies(i.loc),
                false => self.report(i.loc),
            }
            for (v, ty) in i.results.iter().zip(results) {
                let none = Facts::<Mono>::undef(self.t, ty);
                self.set(c, v, Part::Data(none));
            }
            return true;
        }
        let all = self.branch(c, fork, &results, &mut |s, c, arm| {
            for (v, &ty) in i.results.iter().zip(&results) {
                let none = Facts::<Mono>::undef(s.t, ty);
                s.set(c, v, Part::Data(none));
            }
            // On such a way the program has no resource to use, so it does not matter what comes out.
            if !arm.is_unset || i.op == Op::Call {
                s.chosen.push((fork.choice, arm.ways[0]));
                for v in i.results.iter() {
                    s.parts[v] = None;
                }
                if !s.inst(c, id) {
                    c.copy(id, s);
                }
                s.chosen.pop();
            }
            i.results
                .iter()
                .map(|v| match &s.parts[v] {
                    Some(Part::Data(v)) => *v,
                    _ => c.val(Val::value(v), s),
                })
                .collect()
        });
        for (v, new) in i.results.iter().zip(all) {
            self.set(c, v, Part::Data(new));
        }
        true
    }
    /// The data that a choice between places leads to.
    pub(super) fn chosen_data(&mut self, c: C, p: &Part, ty: TypeId) -> Val {
        let forks = forks(core::slice::from_ref(p));
        let (Part::Choice(_, _, of), Some(fork)) = (p, forks.first()) else {
            unreachable!("only a choice depends on a selector");
        };
        let all = self.branch(c, fork, &[ty], &mut |s, c, arm| {
            List::from([s.data(c, of[arm.ways[0]].clone(), ty)])
        });
        all[0]
    }
    pub(super) fn report_copies(&mut self, loc: Loc) {
        if self.failed {
            return;
        }
        self.failed = true;
        let what = text!(
            "this can use more than {COPIES} combinations of resources, and each needs code of its own"
        );
        self.s.diags.push(
            Diag::error(55204, Span::at(loc, 1), what)
                .here("resources are chosen independently of each other here")
                .help("choose resources that belong together with one condition, or put them into arrays and choose an index"),
        );
    }
}

/// An index without the note that threads may differ, for a place that makes the note again.
fn without_promise(c: C, v: Val) -> Val {
    let b = c.out.body();
    match c.out.def(v) {
        Some(d) if b.insts[d].op == Op::NonUniform => b.args(d)[0],
        _ => v,
    }
}
