//! Messages for declarations that can only be understood when they are understood already.

use crate::conform::{MAX_BASES, MAX_INHERITED};
use crate::world::*;
use slag_base::{Diag, List, Map, Text, text};
use slag_ir::{ListId, Sym, Term, TermId};

/// How many steps of a circle are shown. More would hide the message behind them.
const MOST_STEPS: usize = 4;

/// A struct or an interface on a way over its bases.
struct Step {
    of: Sym,
    /// The bases, each with the declaration that it names.
    bases: List<(Sym, Sym)>,
    /// How many of them have been followed.
    done: usize,
}

impl World {
    /// Reports a question that leads back to itself. The answer that is missing becomes an error or stays open.
    pub(crate) fn cycle_error(&mut self, ask: Ask) {
        let s = ask.about();
        let start = self.asked.iter().rposition(|&a| a == ask);
        let steps = &self.asked[start.unwrap_or(self.asked.len())..];
        let mut circle: List<Sym> = steps.iter().map(|a| a.about()).collect();
        circle.dedup();
        if circle.is_empty() {
            circle.push(s);
        }
        if !self.is_new_circle(&circle) {
            return;
        }
        let name = self.name_in_cycle(s);
        let (code, what, help) = match (ask, self.kind(s)) {
            // The bases are read one after the other, so those in front of this one can be asked for.
            (_, Kind::Base) => (
                40002,
                text!(
                    "this base asks for something of {name} that follows from the bases of {name}"
                ),
                (self.kind(self.syms[s].parent) == Kind::Struct)
                    .then(|| text!("name the bases that it asks for in front of it")),
            ),
            (Ask::Value(_), Kind::Case) => (
                40002,
                text!("the value of {name} depends on itself"),
                Some(text!("write a number for one of the cases")),
            ),
            (Ask::Value(_) | Ask::Elements(_), _) => (
                39999,
                text!("the value of {name} depends on itself"),
                Some(text!("write a value that does not use {name}")),
            ),
            (_, Kind::Alias) => (
                40002,
                text!("{name} stands for itself"),
                Some(text!("write the type that {name} stands for")),
            ),
            (Ask::Type(_), Kind::Global | Kind::Field) if self.takes_type_from_value(s) => (
                40002,
                text!("the type of {name} depends on itself"),
                Some(text!("write the type in front of {name}")),
            ),
            _ => (40002, text!("{name} depends on itself"), None),
        };
        let span = self.syms[s].span;
        let mut d = Diag::error(code, span, what);
        if self.kind(s) == Kind::Base {
            d = d.token(self.sources.first_word(span));
        }
        d.help.extend(help);
        self.report_once(self.with_circle(d, &circle, "needs"));
    }
    /// Looks for ways from structs and interfaces over their bases that lead back to themselves or are too long.
    ///
    /// What one call has looked at stays known, because long chains of bases would take the square of their length otherwise.
    pub(crate) fn check_ways_over_bases(&mut self, s: Sym) -> Res<()> {
        if self.followed.contains_key(&s) {
            return Ok(());
        }
        // Where each declaration is on the way. Those that are left stay in here, but something else is at their place then.
        let mut places: Map<Sym, usize> = Map::new();
        let mut way: List<Step> = List::new();
        let mut next = Some(s);
        loop {
            if let Some(s) = next.take() {
                places.insert(s, way.len());
                self.followed.insert(s, 0);
                let bases = self.bases_of(s)?;
                way.push(Step {
                    of: s,
                    bases,
                    done: 0,
                });
            }
            let Some(last) = way.last_mut() else {
                return Ok(());
            };
            let Some(&(_, b)) = last.bases.get(last.done) else {
                self.count_above(last);
                way.pop();
                continue;
            };
            last.done += 1;
            let place = places.get(&b).copied();
            if let Some(start) = place.filter(|&i| way.get(i).is_some_and(|w| w.of == b)) {
                let mut circle: List<Sym> = way[start..].iter().map(|w| w.of).collect();
                // The one that is written first starts the message, wherever the search came from.
                let first = (0..circle.len()).min_by_key(|&i| self.syms[circle[i]].span.start);
                circle.rotate_left(first.unwrap_or(0));
                self.cycle_in_bases(&circle);
            } else if !self.followed.contains_key(&b) {
                next = Some(b);
            }
        }
    }
    /// Notes how many others stand above a declaration whose bases have been followed, and reports the first one that has too many.
    fn count_above(&mut self, step: &Step) {
        // Whoever goes around in a circle never arrives, and that has been reported.
        if self.is_in_circle(step.of) {
            return;
        }
        let is_interface = |s: Sym| self.kind(s) == Kind::Interface;
        let (kind, most) = match is_interface(step.of) {
            true => ("interfaces", MAX_INHERITED),
            false => ("structs", MAX_BASES),
        };
        let same = step
            .bases
            .iter()
            .filter(|b| is_interface(b.1) == is_interface(step.of));
        let counts = same.filter_map(|&(base, of)| Some((*self.followed.get(&of)? + 1, base)));
        let Some((above, base)) = counts.max_by_key(|&(above, _)| above) else {
            return;
        };
        self.followed.insert(step.of, above);
        // What inherits from this one has too many as well, but there is only one place to change.
        if above == most {
            let what = text!("too many {kind} inherit from each other");
            let help = text!("they may do so {most} levels deep");
            self.report_once(Diag::error(39997, self.syms[base].span, what).help(help));
        }
    }
    /// Whether a struct inherits from so many others that this has been reported.
    pub(crate) fn has_too_many_above(&mut self, s: Sym) -> Res<bool> {
        self.check_ways_over_bases(s)?;
        Ok(self.followed.get(&s).is_some_and(|&n| n >= MAX_BASES))
    }
    /// The bases of a type, each with the declaration that it names.
    fn bases_of(&mut self, s: Sym) -> Res<List<(Sym, Sym)>> {
        let mut out = List::new();
        let mut bases = List::from(self.children_of(s));
        bases.retain(|&b| self.kind(b) == Kind::Base);
        for (i, &b) in bases.iter().enumerate() {
            let t = self.type_of(b)?;
            out.extend(self.head(t).map(|(of, _)| (b, of)));
            if i == 0 && bases.len() > 1 && self.kind(s) != Kind::Interface {
                // A base can ask for something that follows from those in front of it, which only this question allows.
                // The first one has none in front of it.
                let (cx, this) = (self.generics(s)?, self.self_ref(s)?);
                self.facets(cx, this)?;
            }
        }
        Ok(out)
    }
    /// Whether a struct inherits from itself, so that everything that follows from it is known to be wrong.
    pub(crate) fn is_in_circle(&self, s: Sym) -> bool {
        self.circles.contains(&s)
    }
    /// Reports structs and interfaces that inherit from each other in a circle.
    pub(crate) fn cycle_in_bases(&mut self, circle: &[Sym]) {
        if !self.is_new_circle(circle) {
            return;
        }
        let (name, span) = (self.name_in_cycle(circle[0]), self.syms[circle[0]].span);
        let d = Diag::error(39999, span, text!("{name} inherits from itself"));
        self.report_once(self.with_circle(d, circle, "inherits from"));
    }
    /// Whether a type has bases or constraints that nobody could find or that were not looked at, so that nobody knows what is missing in it.
    pub(crate) fn has_unknown_bases(&mut self, cx: GenericsId, ty: TermId) -> Res<bool> {
        let facets = self.facets(cx, ty)?;
        if self.has_too_many_bases && facets.len() >= MAX_INHERITED as usize {
            return Ok(true);
        }
        for f in facets.iter() {
            for s in List::from(self.children_of(f.scope)) {
                if self.kind(s) != Kind::Base {
                    continue;
                }
                // A base that is only being looked up now asks for itself here, which has been reported.
                let is_open = matches!(self.types.get(&s), Some(Fact::Busy));
                if is_open || self.type_of(s)?.is_error() {
                    return Ok(true);
                }
            }
        }
        let mut limits = self.generics_table[cx].params.iter();
        // A constraint that is only being read now has reported nothing. It cannot bring the members that it names itself.
        Ok(limits.any(|p| p.subject == ty && p.ty.is_error() && !p.is_unread))
    }
    /// Notes that these declarations need each other. One message about them is enough.
    fn is_new_circle(&mut self, circle: &[Sym]) -> bool {
        let known = circle.iter().any(|s| self.circles.contains(s));
        for &s in circle {
            self.circles.insert(s);
        }
        !known
    }
    /// Shows at each declaration which one follows. Who names itself sees that without an explanation.
    fn with_circle(&self, mut d: Diag, circle: &[Sym], needs: &str) -> Diag {
        if circle.len() < 2 {
            return d;
        }
        let next = circle[1..].iter().chain(&circle[..1]);
        for (i, (&s, &next)) in circle.iter().zip(next).enumerate().take(MOST_STEPS) {
            let (name, next) = (self.name_in_cycle(s), self.name_in_cycle(next));
            let what = text!("{name} {needs} {next}");
            d = match i {
                0 => d.here(what),
                _ => d.label(self.syms[s].span, what),
            };
        }
        d
    }
    /// A base and an extension have no names of their own, so their type is named. A constraint is named by its interface.
    fn name_in_cycle(&self, s: Sym) -> Text {
        let parent = self.syms[s].parent;
        let s = match self.kind(s) {
            Kind::Constraint => return text!("a constraint of '{}'", self.sym_name(parent)),
            Kind::Base => parent,
            _ => s,
        };
        match (self.kind(s), self.types.get(&s)) {
            (Kind::Extension, Some(&Fact::Done(t))) => text!("'{}'", self.show_for(s, t)),
            (Kind::Extension, _) => text!("this extension"),
            _ => text!("'{}'", self.sym_name(s)),
        }
    }
    /// Whether the value of a constant is being calculated, and asks for its own value with other generic arguments.
    ///
    /// Nothing says that this ends, and the constant has one value for all arguments here.
    pub(crate) fn is_recursive(&mut self, s: Sym, args: ListId) -> Res<bool> {
        if !matches!(self.values.get(&s), Some(Fact::Busy)) {
            return Ok(false);
        }
        let own = self.self_ref(s)?;
        if matches!(self.terms.get(own), Term::Ref { args: own, .. } if own == args) {
            return Ok(false);
        }
        if !self.is_new_circle(&[s]) {
            return Ok(true);
        }
        let name = self.name_in_cycle(s);
        let what = text!("the value of {name} needs {name} for other generic arguments");
        let d = Diag::error(39998, self.syms[s].span, what).help(text!(
            "no constant can be calculated from itself; calculate the value in a loop of a function"
        ));
        self.report_once(d);
        Ok(true)
    }
}
