//! Variables of a function that a declaration inside of it names.
//!
//! A `static` variable and the members of a struct are checked like declarations outside of functions, but the names of the function around them are visible there.
//! Such a name hides those further out, although the value of the variable exists only while the function runs.
//!
//! A `static` variable that starts with such a value gets it when the function reaches the declaration for the first time, see `late.rs`.

use crate::check::{Entry, Fx};
use crate::convert::Site;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Name, Span, text};
use slag_ir::{Sym, Term, TermId};
use slag_syntax::{Expr, ExprId};

/// Something that a body had declared when the declaration inside of it was read.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Seen {
    name: Name,
    /// Where it was declared.
    at: Span,
    ty: TermId,
    is_type: bool,
    /// The value of a variable that is known while the program is compiled.
    value: Option<TermId>,
}

impl World {
    /// Whether a variable gets a value before any function runs, from its declaration or from a constructor of its type.
    pub fn starts_early(&mut self, s: Sym) -> Res<bool> {
        if self.is_first_run(s) {
            return Ok(false);
        }
        if self.first_runs.contains_key(&s) {
            return Ok(!self.starts_late(s)?);
        }
        if self.decl(s).init.is_some() {
            return Ok(true);
        }
        // Threads share the variable of a group, so none of them could set it alone, and a ray brings its own value.
        let is_own = self.has(s, flag::STATIC)
            && !self.has(s, flag::SHARED | flag::EXTERN)
            && self.ray_space(s).is_none();
        Ok(is_own && self.start_function(s)?.is_some())
    }
    /// Whether a variable says if a function has reached the declaration of a `static` variable. It starts as `false`.
    pub fn is_first_run(&self, s: Sym) -> bool {
        self.kind(s) == Kind::Global && self.has(s, flag::MADE)
    }
    /// The variable that says whether `s` has its value.
    fn first_run_of(&mut self, s: Sym) -> Sym {
        if let Some(&known) = self.first_runs.get(&s) {
            return known;
        }
        let data = self.syms[s];
        let name = text!("{}HasStarted", self.name(data.name));
        let name = self.names.add(&name);
        // It is no child of the function, so that no name can mean it.
        let run = self.syms.push(SymData {
            name,
            flags: flag::STATIC | flag::LOCAL | flag::MADE,
            ..data
        });
        self.types.insert(run, Fact::Done(TermId::BOOL));
        self.first_runs.insert(s, run);
        run
    }
}

impl Fx<'_> {
    /// The assignment that gives a `static` variable its first value, if that needs a variable of the function or may have to wait for it.
    pub(crate) fn start_inside(&mut self, s: Sym) -> Res<Option<StepId>> {
        let init = self.w.decl(s).init;
        if init.is_some_and(|e| self.needs_variable(e)) {
            self.w.late_starts.insert(s, true);
        } else if !self.w.may_start_late(s)? {
            return Ok(None);
        }
        let (ty, at) = (self.w.type_of(s)?, self.w.syms[s].span);
        let value = match init {
            Some(e) => {
                let value = self.value_for(e, ty)?;
                Some(self.convert(value, ty, Site::Implicit)?)
            }
            None => self.start_value(ty, self.asks_for_zeros(), at)?,
        };
        let Some(value) = value else {
            return Ok(None);
        };
        let run = self.w.first_run_of(s);
        let n = self.w.generics_table[self.cx].params.len() as u32;
        let args = self.w.terms.identity(n);
        let mut global = |s, ty| {
            let t = self.w.terms.add(Term::Ref { sym: s, args });
            self.placed(NodeKind::Global(t), ty, at, Place::Var)
        };
        let place = global(s, ty);
        let has_started = global(run, TermId::BOOL);
        let starts = global(run, TermId::BOOL);
        let yes = self.w.terms.value(TermId::BOOL, 1);
        let yes = self.constant_node(yes, TermId::BOOL, at);
        let mut set = |place, value| {
            let n = self.node(NodeKind::Assign { place, value }, TermId::VOID, at);
            self.step(Step::Expr(n))
        };
        let steps = [set(place, value), set(starts, yes)];
        let (nothing, first) = (self.sequence(&[]), self.sequence(&steps));
        Ok(Some(self.step(Step::If {
            cond: has_started,
            yes: nothing,
            no: Some(first),
            hint: 0,
        })))
    }
    /// Whether an expression names a variable of this body whose value is not known before the program runs.
    fn needs_variable(&self, e: ExprId) -> bool {
        self.ast.parts_of(e).any(|part| {
            let Expr::Name(name) = self.ast.exprs[part] else {
                return false;
            };
            let Some(at) = self.names.iter().rposition(|&(n, _)| n == name) else {
                return false;
            };
            self.local_at(at).is_some_and(|v| v.value.is_none())
        })
    }
    /// The variable with this place among the names. It can belong to the code around a lambda.
    pub(crate) fn local_at(&self, at: usize) -> Option<&Local> {
        let Entry::Local(l) = self.names[at].1 else {
            return None;
        };
        let around = self.lambdas.iter().find(|a| a.starts_after(at));
        Some(&around.map_or(&self.t, |a| a.tree()).locals[l])
    }
    /// Remembers what a declaration inside of this body can name.
    pub(crate) fn keep_around(&mut self, s: Sym) {
        let mut seen = List::new();
        for (at, &(name, entry)) in self.names.iter().enumerate() {
            seen.push(match entry {
                Entry::Local(_) => {
                    let Some(v) = self.local_at(at) else {
                        continue;
                    };
                    // A function that is chosen while the program is compiled is a value of another kind.
                    let value = v.value.filter(|_| !self.w.is_function(v.ty));
                    Seen {
                        name,
                        at: v.span,
                        ty: v.ty,
                        is_type: false,
                        value,
                    }
                }
                Entry::Type(ty, at) => Seen {
                    name,
                    at,
                    ty,
                    is_type: true,
                    value: None,
                },
                Entry::Sym(_) | Entry::Twice(_) => continue,
            });
        }
        self.w.around.insert(s, seen);
    }
    /// What a name means that the function around `inner` has declared for one of its variables, unless something nearer has the name.
    ///
    /// `nearest` is where the nearest of the declarations with this name stands that are no variables.
    pub(crate) fn seen_around(
        &mut self,
        inner: Sym,
        name: Name,
        nearest: Option<Span>,
        span: Span,
    ) -> Option<NodeId> {
        let seen = self.w.around.get(&inner)?;
        // Blocks that contain the place begin after everything that is declared around them.
        let seen = *seen.iter().rfind(|s| s.name == name)?;
        if nearest.is_some_and(|n| n.start > seen.at.start) {
            return None;
        }
        Some(self.node_around(inner, seen, span))
    }
    fn node_around(&mut self, inner: Sym, seen: Seen, span: Span) -> NodeId {
        if self.w.terms.has_error(seen.ty) {
            return self.error_node(span);
        }
        if let Some(value) = seen.value {
            return self.constant_node(value, seen.ty, span);
        }
        let is_known = seen.is_type && !self.w.terms.has_opened(seen.ty);
        if self.needs_values && !is_known {
            return self.refuse_around(inner, seen, span);
        }
        if seen.is_type {
            return self.node(NodeKind::Type(seen.ty), TermId::TYPE, span);
        }
        // Only the type is asked for, and it can depend on which variable it is.
        let local = self.t.locals.push(Local {
            opened: None,
            name: seen.name,
            ty: seen.ty,
            span: seen.at,
            pass: None,
            is_shared: false,
            is_precise: false,
            place: Place::Fixed,
            value: None,
            init: None,
        });
        self.placed(NodeKind::Local(local), seen.ty, span, Place::Fixed)
    }
    fn refuse_around(&mut self, inner: Sym, seen: Seen, span: Span) -> NodeId {
        let name = text!("{}", self.w.name(seen.name));
        let note = text!("'{name}' is declared here");
        if self.w.kind(inner) == Kind::Global {
            let what = text!(
                "a 'static' variable that starts with the value of the local variable '{name}'"
            );
            let help = "declare the 'static' variable without a value, and set it when the function runs for the first time";
            self.report(
                Diag::unsupported(span, what, help)
                    .token(span)
                    .note(seen.at, note),
            );
            return self.error_node(span);
        }
        let owner = text!("{}", self.w.sym_name(inner));
        let what = text!(
            "'{name}' belongs to the function around '{owner}', and nothing inside of '{owner}' can use it"
        );
        self.report(
            Diag::error(30015, span, what)
                .token(span)
                .note(seen.at, note)
                .help(text!(
                    "give '{owner}' a field for the value, or its method a parameter"
                )),
        );
        self.error_node(span)
    }
}
