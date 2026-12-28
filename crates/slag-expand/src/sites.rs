//! What is wrong or worth knowing about the places where a call depends on the type inside of a box.

use crate::Expansion;
use crate::dynamic::Work;
use slag_base::{Diag, List, Map, Severity, Span, Text, text};
use slag_ir::*;
use slag_sema::{Res, World, flag};

/// The calls that choose a function while the program runs, each with its place.
#[derive(Clone, Debug, Default)]
pub(crate) struct Sites(Map<(Span, FuncId), ()>);

impl Sites {
    pub fn bytes(&self) -> usize {
        self.0.bytes()
    }
    pub fn add(&mut self, at: Span, chooser: FuncId) {
        self.0.insert((at, chooser), ());
    }
}

impl Expansion {
    /// Reports the calls for which several types are possible, once all types are known.
    pub(crate) fn report_sites(&mut self, w: &mut World) -> Res<()> {
        for (at, chooser) in self.sites.0.keys().copied().collect::<List<_>>() {
            let Some(Work::Choose(choice)) = self.dynamic.work_of(chooser) else {
                continue;
            };
            let interfaces = choice.interfaces.clone();
            let (args, callee) = (choice.own_args(w), choice.callee());
            let choices = self.choices(w, &interfaces)?;
            if choices.len() < 2 {
                continue;
            }
            if let Some(Term::Ref { sym, args }) = callee.map(|f| w.terms.get(f))
                && let Some(t) = w.unbound_argument(sym, args)?
            {
                let d = w.not_static(sym, t, at);
                w.diags.push(d);
                continue;
            }
            let fixed = interfaces
                .iter()
                .find(|&&i| w.head(i).is_some_and(|(s, _)| w.is_only_for_known_types(s)));
            if let Some(&i) = fixed {
                let name = w.show(i);
                w.diags.push(
                    Diag::error(
                        52008,
                        at,
                        text!("this call depends on the type inside of a value of '{name}', which has the attribute [Specialize]"),
                    )
                    .help(text!("make the type known where the function is called, or remove [Specialize] from '{name}'")),
                );
            } else if self.program.report_sites {
                let mut names = Text::new();
                for with in &choices {
                    if !names.is_empty() {
                        names.push_str(", ");
                    }
                    let types = with.iter().map(|&(t, _)| w.show(t));
                    names.push_str(&Text::joined(types, " with "));
                }
                let n = choices.len();
                let what = text!("this call chooses between {n} possible types: '{names}'");
                // The proofs that the arguments conform to something are arguments too, but have no text.
                let args = args.iter().map(|&t| w.show(t)).filter(|t| !t.is_empty());
                let args = Text::joined(args, ", ");
                let mut d = match args.is_empty() {
                    true => Diag::warning(50102, at, what),
                    false => Diag::warning(50103, at, text!("{what}, with the arguments '{args}'")),
                };
                d.severity = Severity::Note;
                w.diags.push(d);
            }
        }
        Ok(())
    }
    /// Reports parameters that refer to a box itself. Whoever uses one could put a value of another type into it.
    pub(crate) fn check_references(&mut self, w: &mut World, func: Sym, args: ListId) -> Res<()> {
        if w.has(func, flag::LIBRARY) || w.kind(func) != slag_sema::Kind::Func {
            return Ok(());
        }
        let sig = w.sig(func)?;
        for p in w.sig_table[sig].params.clone() {
            let word = match p.pass {
                Pass::Ref => "__ref",
                Pass::ConstRef => "__constref",
                _ => continue,
            };
            let t = w.fill(p.ty, args)?;
            if p.decl.is_some() && w.holds_interface(t)? {
                let t = w.show(t);
                w.diags.push(
                    Diag::error(
                        52010,
                        p.span,
                        text!("a '{word}' parameter cannot have the type '{t}', because it has a value of an interface in it"),
                    )
                    .help("pass it with 'in' or 'inout'"),
                );
            }
        }
        Ok(())
    }
}
