//! Messages for declarations that can only be understood when they are understood already.

use crate::world::*;
use slag_base::{Diag, List, Text, text};
use slag_ir::{ListId, Sym, Term};

/// How many steps of a circle are shown. More would hide the message behind them.
const MOST_STEPS: usize = 4;

impl World {
    /// Reports a question that leads back to itself. The answer that is missing becomes an error or stays open.
    pub(crate) fn cycle_error(&mut self, ask: Ask) {
        let s = ask.about();
        let start = self.asked.iter().rposition(|&a| a == ask);
        let steps = &self.asked[start.unwrap_or(self.asked.len())..];
        let mut circle: List<Sym> = steps.iter().map(|a| a.about()).collect();
        circle.dedup();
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
    /// Reports structs that inherit from each other in a circle.
    pub(crate) fn cycle_in_bases(&mut self, circle: &[Sym]) {
        if !self.is_new_circle(circle) {
            return;
        }
        let (name, span) = (self.name_in_cycle(circle[0]), self.syms[circle[0]].span);
        let d = Diag::error(39999, span, text!("{name} inherits from itself"));
        self.report_once(self.with_circle(d, circle, "inherits from"));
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
    /// A base and an extension have no names of their own, so their type is named.
    fn name_in_cycle(&self, s: Sym) -> Text {
        let s = match self.kind(s) {
            Kind::Base => self.syms[s].parent,
            _ => s,
        };
        match (self.kind(s), self.types.get(&s)) {
            (Kind::Extension, Some(&Fact::Done(t))) => text!("'{}'", self.show(t)),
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
