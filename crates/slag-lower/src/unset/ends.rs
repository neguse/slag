//! What a function has to have set when it ends: its `out` parameters, and the fields of the struct that a constructor makes.

use super::{Search, Writes};
use crate::flow::Flow;
use slag_base::{Diag, List, Loc, Map, Span, Text, text};
use slag_ir::{InstId, Op};

/// How many names one message has. A struct can have very many fields and a constructor very many ends.
const MOST_NAMES: usize = 5;

/// The ends of a function, each with what has no value there.
pub(super) struct Ends {
    all: List<(InstId, Loc)>,
    missing: Map<Loc, Missing>,
}

#[derive(Default)]
struct Missing {
    count: usize,
    /// The first ones, and where they are declared.
    first: List<(Text, Option<Span>)>,
}

impl Ends {
    /// Notes the ends that nothing which sets something can come before.
    pub(super) fn need(&mut self, flow: &Flow, name: &Text, declared: Option<Span>, set: &Writes) {
        let mut last = Loc::NONE;
        for &(id, at) in &self.all {
            // One `return` can have several instructions, which stand next to each other.
            if at == last || set.can_come_before(flow, id) {
                continue;
            }
            last = at;
            let missing = self.missing.get_or_insert_with(at, Missing::default);
            missing.count += 1;
            if missing.first.len() < MOST_NAMES {
                missing.first.push((name.clone(), declared));
            }
        }
    }
}

impl Missing {
    /// `one` with the only name, or `more` with all of them.
    fn named(&self, one: &str, more: &str) -> Text {
        let names: List<Text> = self.first.iter().map(|(n, _)| text!("'{n}'")).collect();
        let hidden = self.count - names.len();
        let list = |some: &[Text]| Text::joined(some, ", ");
        match &names[..] {
            [name] => text!("{one} {name}"),
            all if hidden > 0 => text!("{more} {} and {hidden} more", list(all)),
            [all @ .., last] => text!("{more} {} and {last}", list(all)),
            [] => Text::new(),
        }
    }
}

impl Search<'_> {
    /// The instructions with which the function ends, and where the source ends it.
    pub(super) fn ends(&self) -> Ends {
        // Hardly any exit is one, so looking only at these keeps the search short.
        let exits = self.outline.exits.iter().filter(|e| e.is_end);
        let without_return: List<_> = exits.map(|e| e.insts.clone()).collect();
        let is_end = |id: InstId| {
            let mut all = without_return.iter();
            all.any(|insts| insts.contains(&(id.0 as usize)))
        };
        let all = self.f.body.order.as_slice().iter();
        let is_alive = |id| self.alive.contains(&self.flow.block_of(id));
        let all = all.filter(|&&id| self.inst(id).op == Op::Return && is_alive(id));
        let place = |&id: &InstId| match is_end(id) {
            true => (id, self.outline.end),
            false => (id, self.inst(id).loc),
        };
        Ends {
            all: all.map(place).collect(),
            missing: Map::new(),
        }
    }
    /// Reports the ends at which `out` parameters have no value.
    pub(super) fn report_outs(&mut self, ends: &Ends) {
        for (&at, missing) in ends.missing.iter() {
            let named = missing.named("the 'out' parameter", "the 'out' parameters");
            let help = match &missing.first[..] {
                [(name, _)] => {
                    text!("set '{name}' before, because the caller gets what it has at the end")
                }
                _ => text!("set them before, because the caller gets what they have at the end"),
            };
            let at = self.w.sources.token(at);
            let what = text!("the function ends here, but nothing has set {named}");
            self.w.diags.push(Diag::warning(41018, at, what).help(help));
        }
    }
    /// Reports the ends at which the base of the new struct has no value.
    pub(super) fn report_base(&mut self, ends: &Ends) {
        for (&at, missing) in ends.missing.iter() {
            for (base, declared) in &missing.first {
                let at = self.w.sources.token(at);
                let what = text!(
                    "the constructor ends here, but nothing has set the fields of the base '{base}'"
                );
                let help = text!(
                    "set them in the constructor, or give '{base}' a constructor that needs no arguments"
                );
                let mut d = Diag::warning(41020, at, what);
                if let &Some(declared) = declared {
                    d = d.label(declared, "nothing makes one without arguments");
                }
                self.w.diags.push(d.help(help));
            }
        }
    }
    /// Reports the ends at which fields of the new struct have no value.
    pub(super) fn report_fields(&mut self, ends: &Ends) {
        for (&at, missing) in ends.missing.iter() {
            let named = missing.named("the field", "the fields");
            let help = match &missing.first[..] {
                [(name, _)] => text!(
                    "set '{name}' in the constructor, or give it a value where it is declared"
                ),
                _ => text!(
                    "set them in the constructor, or give them a value where they are declared"
                ),
            };
            let at = self.w.sources.token(at);
            let what = text!("the constructor ends here, but nothing has set {named}");
            let mut d = Diag::warning(41020, at, what);
            for &(_, declared) in &missing.first {
                if let Some(declared) = declared {
                    d = d.label(declared, "it is declared without a value");
                }
            }
            self.w.diags.push(d.help(help));
        }
    }
}
