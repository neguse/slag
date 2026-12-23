//! What is wrong or worth knowing about the places where a call depends on the type inside of a box.

use crate::Expansion;
use crate::dynamic::Work;
use crate::func::Copying;
use slag_base::{Diag, List, Map, Severity, Span, Text, text};
use slag_ir::*;
use slag_sema::{Res, World, flag};

/// The calls that choose a function while the program runs, each with its place.
#[derive(Clone, Debug, Default)]
pub(crate) struct Sites(Map<(Span, FuncId), ()>);

impl Sites {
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
            let choices = self.choices(w, &interfaces)?;
            if choices.len() < 2 {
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
                    let types: List<Text> = with.iter().map(|&(t, _)| w.show(t)).collect();
                    if !names.is_empty() {
                        names.push_str(", ");
                    }
                    names.push_str(&types.join(" with "));
                }
                let n = choices.len();
                let mut d = Diag::warning(
                    50102,
                    at,
                    text!("this call chooses between {n} possible types: '{names}'"),
                );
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

/// Whether an operand reads a local variable of a function that nothing writes to.
pub(crate) fn is_never_written(c: &Copying<'_>, v: Val) -> bool {
    let Operand::Value(v) = v.operand::<TermId>() else {
        return false;
    };
    let load = c
        .src
        .insts
        .iter()
        .find(|(_, i)| i.results.first() == Some(v));
    let Some((load, _)) = load.filter(|(_, i)| i.op == Op::Load) else {
        return false;
    };
    let from = c.src.args(load)[0];
    let Operand::Value(a) = from.operand::<TermId>() else {
        return false;
    };
    let is_var = c
        .src
        .insts
        .iter()
        .any(|(_, i)| i.op == Op::Var && i.results.first() == Some(a));
    is_var
        && c.src
            .insts
            .iter()
            .all(|(id, i)| i.op == Op::Load || !c.src.args(id).contains(&from))
}
