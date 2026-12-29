//! Finds variables outside of functions that are read although nothing in their module ever sets them.
//!
//! Which function runs first is not known, so one possible write anywhere is enough to say nothing.

use super::{Does, Search, Use, holds_nothing};
use crate::references::Outline;
use slag_base::{Diag, List, Loc, Map, Set, bytes_in, text};
use slag_ir::{Atomic, Op, Sym, Term, TermId, Val};
use slag_sema::{ModuleId, Res, World};

/// What the functions of the program do with the variables that have no value at the start.
#[derive(Clone, Default, Debug)]
pub struct Globals {
    uses: Map<Sym, Uses>,
}

#[derive(Clone, Default, Debug)]
struct Uses {
    /// The fields that some function can set.
    parts: Set<u32>,
    /// Some function can set all of the variable.
    is_set: bool,
    /// Where the source names the variable, and what needs its value there.
    reads: List<(Loc, Loc)>,
}

impl Globals {
    pub fn bytes(&self) -> usize {
        let Globals { uses } = self;
        let parts: usize = uses.values().map(|u| u.parts.bytes()).sum();
        uses.bytes() + bytes_in(uses.values().map(|u| &u.reads)) + parts
    }
    /// The variables that a function uses and that belong to its own module. Other modules are checked without it.
    pub(super) fn of_module(&self, w: &World, function: Sym, outline: &Outline) -> Set<Sym> {
        let m = w.module_of(function);
        let used = outline.told.globals.iter().copied();
        used.filter(|&g| w.module_of(g) == m).collect()
    }
    pub(crate) fn check(&self, w: &mut World, m: ModuleId) -> Res<()> {
        for (&g, uses) in self.uses.iter() {
            if uses.is_set || uses.reads.is_empty() || w.module_of(g) != m {
                continue;
            }
            if !uses.parts.is_empty() {
                w.check_shared_start(g, &uses.parts)?;
                continue;
            }
            let ty = w.type_of(g)?;
            // An object needs a value, and that has its own check.
            if holds_nothing(w, ty)? || w.holds_reference(ty)? || w.starts_early(g)? {
                continue;
            }
            w.never_set.insert(g);
            let name = text!("{}", w.sym_name(g));
            // Shaders in HLSL can have a name that makes them GLSL, where the host sets less by itself.
            let help = match w.place_without_host(g) {
                // Such a variable cannot have a value where it is declared.
                None if w.has(g, slag_sema::flag::SHARED) => text!(
                    "let one thread set '{name}', and let the others wait for it with 'GroupMemoryBarrierWithGroupSync()'"
                ),
                None => {
                    text!("set '{name}' before it is used, or give it a value where it is declared")
                }
                Some(false) => text!(
                    "set '{name}' before it is used, or write 'uniform' before its type if the host sets it, because in a GLSL file other variables belong to the shader"
                ),
                Some(true) => text!(
                    "declare it as 'ConstantBuffer<{}> {name}' if the host sets it, because in a GLSL file a plain variable belongs to the shader",
                    w.show(ty)
                ),
            };
            let mut told = Set::new();
            for &(at, token) in &uses.reads {
                if !told.insert(token) {
                    continue;
                }
                let (at, token) = (w.sources.word_at(at), w.sources.token(token));
                let what = text!("'{name}' is used here, but nothing in this module ever sets it");
                let mut d = Diag::warning(41017, at, what)
                    .label(w.syms[g].span, "it is declared without a value")
                    .help(help.clone());
                if at != token {
                    d = d.token(token);
                }
                w.diags.push(d);
            }
        }
        Ok(())
    }
}

/// The variable whose address an operand is.
fn global(w: &World, v: Val) -> Option<Sym> {
    match w.terms.get(v.as_const::<TermId>()?) {
        Term::Ref { sym, .. } => Some(sym),
        _ => None,
    }
}

impl Search<'_> {
    pub(super) fn note_globals(&mut self, of_module: &Set<Sym>, out: &mut Globals) -> Res<()> {
        if of_module.is_empty() {
            return Ok(());
        }
        let mut found: List<(Sym, Use)> = List::new();
        for &id in self.f.body.order.as_slice() {
            for (k, &v) in self.f.body.args(id).iter().enumerate() {
                let g = global(self.w, v).filter(|g| of_module.contains(g));
                found.extend(g.map(|g| (g, (id, k as u32))));
            }
        }
        for (g, first) in found {
            let part = match self.inst(first.0) {
                i if i.op == Op::FieldPtr => Some(i.data),
                _ => None,
            };
            let users = match self.leads_on(first) {
                Some(inside) => self
                    .uses_of_place(inside)
                    .into_iter()
                    .map(|u| u.1)
                    .collect(),
                None => List::from([first]),
            };
            for u in users {
                let does = self.does_with_global(u)?;
                let uses = out.uses.get_or_insert_with(g, Uses::default);
                match does {
                    Does::Writes => match part {
                        Some(f) => {
                            uses.parts.insert(f);
                        }
                        None => uses.is_set = true,
                    },
                    Does::Reads if self.matters[u.0] => {
                        // A buffer in brackets is only read where its element is.
                        let brings = |op| matches!(op, Op::Load | Op::Elem | Op::BufPtr);
                        let at = self.place_through(u.0, brings);
                        uses.reads.push((self.name_at(u.0), at));
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }
    fn does_with_global(&mut self, u: Use) -> Res<Does> {
        // An operation on an `Atomic` reads what is there before it writes, unless it is `store`.
        let i = *self.inst(u.0);
        if i.op == Op::Atomic && Atomic::from_bits(i.data) != Atomic::Store && self.is_atomic(u) {
            return Ok(Does::Reads);
        }
        self.does_with_address(u)
    }
    /// Whether the place that an operand leads to is an `Atomic`, not a number that a function changes in one step.
    fn is_atomic(&mut self, (id, k): Use) -> bool {
        let v = self.f.body.args(id)[k as usize];
        let ty = match v
            .as_value()
            .map(|v| self.w.terms.get(self.f.body.values[v]))
        {
            Some(Term::Mode { ty, .. }) => Some(ty),
            Some(_) => None,
            None => global(self.w, v).and_then(|g| self.w.type_of(g).ok()),
        };
        let magic = match ty.map(|t| self.w.terms.get(t)) {
            Some(Term::Ref { sym, .. }) => self.w.magic.get(&sym),
            _ => None,
        };
        magic.is_some_and(|&m| self.w.name(m) == "atomic")
    }
}
