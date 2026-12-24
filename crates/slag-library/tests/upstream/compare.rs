//! Finds for every declaration of one library what the other has in its place.
//!
//! Libraries may divide the same functions differently: one generic function, or one for each type.
//! So a declaration has a partner when the other library accepts all calls that it accepts,
//! and where no single one does, it is taken apart into the cases of its generic parameters.

use crate::read::*;
use std::collections::BTreeMap;

const SCALARS: [&str; 12] = [
    "bool", "int8_t", "int16_t", "int", "int64_t", "uint8_t", "uint16_t", "uint", "uint64_t",
    "half", "float", "double",
];
const SHAPES: [&str; 5] = [
    "__Shape1D",
    "__Shape2D",
    "__Shape3D",
    "__ShapeCube",
    "__ShapeBuffer",
];

/// Whether the checker has this built in: an operator on numbers, or a conversion between them.
///
/// Every expression uses these, so the checker decides them without a look at declarations.
fn is_the_checkers(i: &Item) -> bool {
    let is_number = |t: &Term| match t {
        Term::Param(p) => {
            let limits = i.bounds.iter().filter(|(t, _)| *t == Term::Param(*p));
            let limits: Vec<_> = limits.map(|(_, to)| to).collect();
            // `FromType : __BuiltinScalarType` or no bound at all, as for the elements of a vector.
            limits.iter().all(|to| {
                matches!(to, Term::Is(n, _) if n.starts_with("__Builtin") || n == "__EnumType" || n == "IFloatingPointCoopElement")
            })
        }
        Term::Is(name, args) => {
            args.is_empty() && SCALARS.contains(&name.as_str())
                || matches!(name.as_str(), "vector" | "matrix")
        }
    };
    let is_operator = i.name.split(' ').next_back().is_some_and(|n| {
        !n.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '$')) && n != ","
    });
    let is_scalar = |t: &Term| matches!(t, Term::Is(..)) && is_number(t);
    match i.kind {
        Kind::Function if is_operator => {
            let mut all = i.params.iter().map(|p| &p.ty);
            // `T operator+ <T : IArithmetic>(T, T)` is for types of a program.
            i.owner.is_none() && all.all(is_number)
        }
        Kind::Function if i.name == "$init" && i.marks.contains_key("cost") => {
            i.owner.as_ref().is_some_and(is_scalar) && i.params.iter().all(|p| is_number(&p.ty))
        }
        _ => false,
    }
}

/// Something in which the libraries differ.
pub struct Difference {
    /// `missing`, `extra`, or what is different in the two declarations.
    pub what: &'static str,
    /// The declaration of upstream, or ours when upstream has none.
    pub item: String,
    pub place: String,
    /// What upstream has and what we have.
    pub sides: Option<(String, String)>,
}

type Values = Vec<Option<Term>>;
type Index<'a> = BTreeMap<(Kind, &'a str, usize), Vec<&'a Item>>;

impl Library {
    pub fn index(&self) -> Index<'_> {
        let mut out = Index::new();
        for i in self.items.iter().filter(|i| !i.is_hidden()) {
            let key = (i.kind, i.name.as_str(), i.params.len());
            out.entry(key).or_default().push(i);
        }
        out
    }

    /// Replaces the names that a type gives to other types and to numbers by what they stand for.
    fn plain(&self, t: &Term, given: &[(Term, Term)]) -> Term {
        let Term::Is(name, args) = t else {
            return t.clone();
        };
        let args: Vec<Term> = args.iter().map(|a| self.plain(a, given)).collect();
        if let (Some(member), [owner]) = (name.strip_prefix('.'), &args[..]) {
            for f in self.facts.iter().filter(|f| f.name == member) {
                let mut values = vec![None; f.generics];
                if self.matches(&f.owner, owner, &mut values, given)
                    && self.hold(&f.bounds, &values, given, 4)
                {
                    return f.value.with(&values);
                }
            }
        }
        folded(Term::Is(name.clone(), args))
    }

    /// Whether a term has the form of a pattern, whose parameters get values.
    fn matches(&self, p: &Term, t: &Term, values: &mut Values, given: &[(Term, Term)]) -> bool {
        let mut computed = Vec::new();
        form(p, t, values, &mut computed)
            && computed
                .iter()
                .all(|(p, t)| self.plain(&p.with(values), given) == *t)
    }

    fn hold(
        &self,
        bounds: &[(Term, Term)],
        values: &Values,
        given: &[(Term, Term)],
        depth: u32,
    ) -> bool {
        bounds.iter().all(|(t, interface)| {
            let t = self.plain(&t.with(values), given);
            let interface = self.plain(&interface.with(values), given);
            self.conforms(&t, &interface, given, depth)
        })
    }

    fn conforms(&self, t: &Term, to: &Term, given: &[(Term, Term)], depth: u32) -> bool {
        self.reaches(t, to, given, depth, depth)
    }
    /// Whether at most `steps` conformances lead from a type to an interface. `depth` ends the search for what they need.
    fn reaches(&self, t: &Term, to: &Term, given: &[(Term, Term)], steps: u32, depth: u32) -> bool {
        if t == to {
            return true;
        }
        if steps == 0 || depth == 0 {
            return false;
        }
        let found = given.iter().filter(|(l, _)| l == t);
        if found
            .into_iter()
            .any(|(_, i)| self.reaches(i, to, &[], steps - 1, depth - 1))
        {
            return true;
        }
        let all = self.items.iter().filter(|i| i.kind == Kind::Conformance);
        all.into_iter().any(|i| {
            let mut values = vec![None; i.generics.len()];
            let mut computed = Vec::new();
            let result = i.result.as_ref().unwrap();
            form(i.owner.as_ref().unwrap(), t, &mut values, &mut computed)
                && computed.is_empty()
                && self.reaches(&result.with(&values), to, &[], steps - 1, depth - 1)
                && self.hold(&i.bounds, &values, given, depth - 1)
        })
    }
}

/// Compares the forms of a pattern and a term. What has to be computed first comes out as `computed`.
fn form(p: &Term, t: &Term, values: &mut Values, computed: &mut Vec<(Term, Term)>) -> bool {
    match (p, t) {
        (Term::Param(i), _) => match &values[*i] {
            Some(v) => v == t,
            None => {
                values[*i] = Some(t.clone());
                true
            }
        },
        (Term::Is(name, args), _) if name.starts_with(['.', '+', '-', '*']) && !args.is_empty() => {
            computed.push((p.clone(), t.clone()));
            true
        }
        (Term::Is(a, p), Term::Is(b, t)) => {
            a == b
                && p.len() == t.len()
                && p.iter().zip(t).all(|(p, t)| form(p, t, values, computed))
        }
        _ => false,
    }
}

impl Item {
    fn is_hidden(&self) -> bool {
        self.marks.contains_key("hidden")
    }
    fn mark(&self, name: &str) -> String {
        match self.marks.get(name) {
            None => "no".into(),
            Some(value) if value.is_empty() => "yes".into(),
            Some(value) => value.clone(),
        }
    }
    /// The item with a value for one of its generic parameters.
    fn with(&self, param: usize, value: &Term, lib: &Library) -> Item {
        let mut values = vec![None; self.generics.len()];
        values[param] = Some(value.clone());
        let mut out = self.clone();
        out.bounds.retain(|(t, _)| *t != Term::Param(param));
        let given = out.bounds.clone();
        let put = |t: &mut Term| *t = lib.plain(&t.with(&values), &given);
        out.owner.iter_mut().for_each(put);
        out.result.iter_mut().for_each(put);
        out.wheres.iter_mut().for_each(put);
        for p in &mut out.params {
            put(&mut p.ty);
        }
        for (t, i) in &mut out.bounds {
            put(t);
            put(i);
        }
        out
    }
    fn terms(&self) -> impl Iterator<Item = &Term> {
        self.owner.iter().chain(self.params.iter().map(|p| &p.ty))
    }
    /// All values that a generic parameter can have, if there are few.
    fn domain(&self, param: usize, lib: &Library) -> Vec<Term> {
        let own: Vec<_> = self
            .bounds
            .iter()
            .filter(|(t, _)| *t == Term::Param(param))
            .collect();
        if !own.is_empty() {
            let all = SCALARS.iter().chain(&SHAPES).map(|s| atom(s));
            return all
                .filter(|t| own.iter().all(|(_, i)| lib.conforms(t, i, &[], 6)))
                .collect();
        }
        let numbers = |r: std::ops::RangeInclusive<i64>| r.map(|n| atom(&n.to_string())).collect();
        let named = |owner: &str, names: &[&str]| -> Vec<Term> {
            let all = names
                .iter()
                .map(|n| Term::Is(format!(".{n}"), vec![atom(owner)]));
            all.collect()
        };
        match self.generics[param].ty.as_ref() {
            Some(t) if *t == atom("bool") => return vec![atom("false"), atom("true")],
            Some(t) if *t == atom("MatrixLayoutMode") => {
                return named("MatrixLayoutMode", &["Unknown", "RowMajor", "ColumnMajor"]);
            }
            Some(t) if *t == atom("Access") => {
                return named("Access", &["ReadWrite", "Read", "Immutable"]);
            }
            _ => {}
        }
        for t in self.terms() {
            match place_of(t, param) {
                Some(("vector" | "matrix", _)) => return numbers(1..=4),
                Some(("_Texture", 2 | 3 | 6 | 7)) => return numbers(0..=1),
                Some(("_Texture", 5)) => return numbers(0..=4),
                _ => {}
            }
        }
        Vec::new()
    }
}

/// Of what a parameter is an argument, and which.
fn place_of(t: &Term, param: usize) -> Option<(&str, usize)> {
    let Term::Is(name, args) = t else {
        return None;
    };
    let own = args.iter().position(|a| *a == Term::Param(param));
    match own {
        Some(i) => Some((name, i)),
        None => args.iter().find_map(|a| place_of(a, param)),
    }
}

/// What a call of `item` gets from `other`, if that accepts all of them: values for its generic parameters.
fn covered(item: &Item, of: &Library, other: &Item, by: &Library) -> Option<Values> {
    let mut values = vec![None; other.generics.len()];
    let mut computed = Vec::new();
    match (&other.owner, &item.owner) {
        (Some(p), Some(t)) => form(p, t, &mut values, &mut computed).then_some(())?,
        (None, None) => {}
        _ => return None,
    }
    for (p, t) in other.params.iter().zip(&item.params) {
        form(&p.ty, &t.ty, &mut values, &mut computed).then_some(())?;
    }
    // What only the result mentions has to be written at the call.
    if let (Some(p), Some(t)) = (&other.result, &item.result) {
        let mut with_result = values.clone();
        let mut more = Vec::new();
        if form(p, t, &mut with_result, &mut more) {
            values = with_result;
        }
    }
    let own = item.generics.len() - item.outer;
    if other.generics.len() - other.outer == own {
        for i in 0..own {
            values[other.outer + i].get_or_insert(Term::Param(item.outer + i));
        }
    }
    let given = &item.bounds;
    let both = |t: &Term| of.plain(&by.plain(t, given), given);
    let fits = computed
        .iter()
        .all(|(p, t)| both(&p.with(&values)) == both(t));
    let hold = other.bounds.iter().all(|(t, i)| {
        let (t, i) = (both(&t.with(&values)), both(&i.with(&values)));
        of.conforms(&t, &i, given, 6)
    });
    (fits && hold).then_some(values)
}

impl Library {
    /// Whether another function is the derivative of this one.
    fn gives_derivative(&self, i: &Item) -> bool {
        let same = |by: &&Item| by.name == i.name && by.params.len() == i.params.len();
        let mut all = self.derived.iter().filter(same);
        all.any(|by| covered(i, self, by, self).is_some())
    }
}

/// In what two declarations differ that accept the same calls.
fn differences(
    item: &Item,
    of: &Library,
    other: &Item,
    values: &Values,
    by: &Library,
) -> Vec<Pair> {
    let mut out = Vec::new();
    let mut check = |what, a: String, b: String| {
        if a != b {
            out.push((what, a, b));
        }
    };
    let given = &item.bounds;
    let both = |t: &Term| of.plain(&by.plain(t, given), given);
    let mine = |t: &Term| show(&both(t), &item.generics);
    let own = |t: &Term| show(&both(&t.with(values)), &item.generics);
    let text = |t: Option<String>| t.unwrap_or_default();
    check(
        "result",
        text(item.result.as_ref().map(mine)),
        text(other.result.as_ref().map(own)),
    );
    let passes = |i: &Item| {
        i.params
            .iter()
            .map(|p| format!("{}_", p.pass))
            .collect::<Vec<_>>()
    };
    check("passing", passes(item).join(", "), passes(other).join(", "));
    let defaults = |i: &Item, show: &dyn Fn(&Term) -> String| {
        let all = i.params.iter().map(|p| text(p.default.as_ref().map(show)));
        all.collect::<Vec<_>>().join(", ")
    };
    check("defaults", defaults(item, &mine), defaults(other, &own));
    for name in [
        "cost",
        "rank",
        "deprecated",
        "removed",
        "static",
        "this",
        "value",
    ] {
        check(name, item.mark(name), other.mark(name));
    }
    let derivative = |i: &Item, lib: &Library| match i.mark("derivative") {
        given if given != "no" => given,
        _ if lib.gives_derivative(i) => "yes".into(),
        // A derivative goes through what stands in the place of the call.
        _ if i.has_body && other.has_body && item.can_pass_derivative() => i.mark("in place"),
        _ => "no".into(),
    };
    let (a, b) = (derivative(item, of), derivative(other, by));
    // The compiler knows whether an instruction has a derivative, and the declaration does not say it.
    if a != "no" || !item.marks.contains_key("instruction") {
        check("derivative", a, b);
    }
    let limits = |i: &Item, show: &dyn Fn(&Term) -> String| {
        let mut all: Vec<String> = i.wheres.iter().map(show).collect();
        all.sort();
        all.join(", ")
    };
    check("constraints", limits(item, &mine), limits(other, &own));
    let (a, b) = (
        item.generics.len() - item.outer,
        other.generics.len() - other.outer,
    );
    let order = |i: &Item, show: &dyn Fn(&Term) -> String| {
        let all = (i.outer..i.generics.len()).map(|p| show(&Term::Param(p)));
        all.collect::<Vec<_>>().join(", ")
    };
    if a == b {
        check("order", order(item, &mine), order(other, &own));
    }
    if item.need != other.need {
        let needs = |i: &Item| match i.says.is_empty() {
            true => format!("{:?}", i.need),
            false => i.says.clone(),
        };
        // Upstream's checker takes what this needs from its body, which is not read here.
        let what = match item.has_body && item.says.is_empty() {
            true => "needs of the body",
            false => "needs",
        };
        out.push((what, needs(item), needs(other)));
    }
    out
}

type Pair = (&'static str, String, String);

/// Finds what upstream has and we do not, what we have and upstream does not, and what is not the same.
pub fn compare(theirs: &Library, ours: &Library) -> Vec<Difference> {
    let mut out = Vec::new();
    let search = Search {
        of: theirs,
        by: ours,
        index: ours.index(),
    };
    let is_compared =
        |i: &&Item| !i.is_hidden() && !i.marks.contains_key("around") && !is_the_checkers(i);
    for i in theirs.items.iter().filter(is_compared) {
        for (part, found) in search.partners(i) {
            let difference = |what, sides| Difference {
                what,
                item: part.to_string(),
                place: i.place.clone(),
                sides,
            };
            match found {
                None => out.push(difference("missing", None)),
                Some(all) => {
                    let all = all.into_iter();
                    out.extend(all.map(|(what, a, b)| difference(what, Some((a, b)))));
                }
            }
        }
    }
    let search = Search {
        of: ours,
        by: theirs,
        index: theirs.index(),
    };
    for i in ours
        .items
        .iter()
        .filter(is_compared)
        .filter(|i| !i.is_own())
    {
        for (part, found) in search.partners(i) {
            if found.is_none() {
                out.push(Difference {
                    what: "extra",
                    item: part.to_string(),
                    place: i.place.clone(),
                    sides: None,
                });
            }
        }
    }
    out
}

impl Item {
    /// Whether numbers with a derivative can go in and come out.
    fn can_pass_derivative(&self) -> bool {
        let can = |t: &Term| match t {
            Term::Param(p) => self.generics.get(*p).is_some_and(|g| g.ty.is_none()),
            Term::Is(name, args) => match (name.as_str(), args.first()) {
                ("float" | "half" | "double" | "Optional" | "DifferentialPair", _) => true,
                ("vector" | "matrix" | "Array" | "CoopVec", Some(Term::Is(of, _))) => {
                    matches!(of.as_str(), "float" | "half" | "double")
                }
                ("vector" | "matrix" | "Array" | "CoopVec", _) => true,
                (name, Some(_)) => name.starts_with('.'),
                _ => false,
            },
        };
        let mut inputs = self.params.iter().filter(|p| !p.pass.starts_with("out"));
        let mut outputs = self.params.iter().filter(|p| p.pass.contains("out"));
        let takes = self.owner.as_ref().is_some_and(can) || inputs.any(|p| can(&p.ty));
        takes && (self.result.as_ref().is_some_and(can) || outputs.any(|p| can(&p.ty)))
    }
    /// Names with two underscores are the library's own business.
    fn is_own(&self) -> bool {
        let is_own = |t: &Option<Term>| match t {
            Some(Term::Is(name, _)) => name.starts_with("__"),
            _ => false,
        };
        self.name.starts_with("__")
            || is_own(&self.owner)
            || self.kind == Kind::Conformance && is_own(&self.result)
    }
}

struct Search<'a> {
    of: &'a Library,
    by: &'a Library,
    index: Index<'a>,
}

impl Search<'_> {
    /// The parts of a declaration that have the same partner, and in what they differ from it.
    fn partners(&self, item: &Item) -> Vec<(Item, Option<Vec<Pair>>)> {
        if item.kind == Kind::Conformance {
            return self.conformance(item, 3);
        }
        let key = (item.kind, item.name.as_str(), item.params.len());
        let candidates = self.index.get(&key).map_or(&[][..], |c| &c[..]);
        // The name of a type inside another one is found like a function: extensions may give it several meanings.
        if item.kind == Kind::Type || item.kind == Kind::Alias && item.owner.is_none() {
            let all = candidates.iter().map(|c| self.types(item, c));
            let found = all.min_by_key(|d| d.len());
            return vec![(item.clone(), found)];
        }
        let mut item = item.clone();
        let given = item.bounds.clone();
        item.owner = item.owner.map(|t| self.of.plain(&t, &given));
        for p in &mut item.params {
            p.ty = self.of.plain(&p.ty, &given);
        }
        self.parts(&item, candidates, 5)
    }

    fn parts(&self, item: &Item, all: &[&Item], depth: u32) -> Vec<(Item, Option<Vec<Pair>>)> {
        let mut best: Option<Vec<Pair>> = None;
        for c in all {
            if let Some(values) = covered(item, self.of, c, self.by) {
                let found = differences(item, self.of, c, &values, self.by);
                if best.as_ref().is_none_or(|b| found.len() < b.len()) {
                    best = Some(found);
                }
            }
        }
        if best.is_some() || depth == 0 {
            return vec![(item.clone(), best)];
        }
        // A parameter is worth a look when a candidate has something definite in its place.
        let mut definite = vec![false; item.generics.len()];
        for c in all {
            let mut values = vec![None; item.generics.len()];
            let mut computed = Vec::new();
            let pairs = item.owner.iter().zip(&c.owner);
            let pairs = pairs.chain(
                item.params
                    .iter()
                    .zip(&c.params)
                    .map(|(a, b)| (&a.ty, &b.ty)),
            );
            let mut fits = true;
            for (a, b) in pairs {
                fits &= form(a, b, &mut values, &mut computed);
            }
            for (d, v) in definite.iter_mut().zip(&values) {
                *d |= matches!(v, Some(Term::Is(..))) && fits;
            }
            // A size that is computed depends on parameters that are definite in the candidate.
            for (p, t) in computed.iter().filter(|(_, t)| t.number().is_some()) {
                for (i, d) in definite.iter_mut().enumerate() {
                    *d |= p.mentions(i) && t.number().is_some();
                }
            }
        }
        for (i, _) in definite.iter().enumerate().filter(|(_, d)| **d) {
            let domain = item.domain(i, self.of);
            let parts = domain.iter().flat_map(|v| {
                let part = item.with(i, v, self.of);
                self.parts(&part, all, depth - 1)
            });
            let parts: Vec<_> = parts.collect();
            if parts.iter().any(|(_, found)| found.is_some()) {
                return parts;
            }
        }
        vec![(item.clone(), None)]
    }

    fn conformance(&self, item: &Item, depth: u32) -> Vec<(Item, Option<Vec<Pair>>)> {
        let (t, to) = (item.owner.as_ref().unwrap(), item.result.as_ref().unwrap());
        // The number of steps counts in overload resolution.
        let steps = |lib: &Library| (1..=8).find(|&n| lib.reaches(t, to, &item.bounds, n, 8));
        if let Some(ours) = steps(self.by) {
            let theirs = steps(self.of).unwrap_or(1);
            let differ = (theirs != ours).then(|| ("steps", theirs.to_string(), ours.to_string()));
            return vec![(item.clone(), Some(differ.into_iter().collect()))];
        }
        for i in 0..item.generics.len() {
            if depth == 0 || !(t.mentions(i) || to.mentions(i)) {
                continue;
            }
            let domain = item.domain(i, self.of);
            let parts = domain.iter().flat_map(|v| {
                let part = item.with(i, v, self.of);
                self.conformance(&part, depth - 1)
            });
            let parts: Vec<_> = parts.collect();
            if parts.iter().any(|(_, found)| found.is_some()) {
                return parts;
            }
        }
        vec![(item.clone(), None)]
    }

    /// Two types, or two names for a type, are compared as they are written.
    fn types(&self, item: &Item, other: &Item) -> Vec<Pair> {
        let mut out = Vec::new();
        let mut check = |what, f: &dyn Fn(&Item) -> String| {
            let (a, b) = (f(item), f(other));
            if a != b {
                out.push((what, a, b));
            }
        };
        let text = |i: &Item, t: &Option<Term>| match t {
            Some(t) => show(t, &i.generics),
            None => String::new(),
        };
        check("kind", &|i| i.mark("kind"));
        check("parameters", &|i| {
            let all = i.generics.iter().map(|g| match &g.default {
                None => format!("{}: {}", g.name, text(i, &g.ty)),
                Some(_) => format!("{}: {} = {}", g.name, text(i, &g.ty), text(i, &g.default)),
            });
            all.collect::<Vec<_>>().join(", ")
        });
        check("constraints", &|i| {
            let bounds = i
                .bounds
                .iter()
                .map(|(t, to)| format!("{} : {}", show(t, &i.generics), show(to, &i.generics)));
            let mut all: Vec<String> = bounds.collect();
            all.extend(i.wheres.iter().map(|w| show(w, &i.generics)));
            all.sort();
            all.join(", ")
        });
        check("result", &|i| text(i, &i.result));
        for name in ["sealed", "ValueTypeOnly", "NonCopyableType"] {
            check(name, &|i| i.mark(name));
        }
        if item.need != other.need {
            check("needs", &|i| i.says.clone());
        }
        out
    }
}
