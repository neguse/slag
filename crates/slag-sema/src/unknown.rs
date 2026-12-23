//! Says why a value is not known while compiling.

use crate::check::Fx;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Text, text};
use slag_ir::{Sym, Term, TermId};
use slag_syntax::ExprId;

/// Where a value comes from that is only known later, and what the user can do about it.
struct Cause {
    note: Text,
    help: Option<Text>,
}

impl Fx<'_> {
    /// Reports a value that has to be known while compiling and is not.
    pub(crate) fn not_constant(&mut self, n: NodeId) {
        if self.is_error(n) {
            return;
        }
        let what = "the value of this expression has to be known while compiling";
        let mut d = Diag::error(39999, self.span(n), what);
        let mut open = List::from([n]);
        while let Some(n) = open.pop() {
            let span = self.span(n);
            let (at, cause) = match self.t.nodes[n].kind {
                NodeKind::Local(l) => (self.t.locals[l].span, self.unknown_local(l)),
                NodeKind::Global(t) => match self.w.terms.get(t) {
                    Term::Ref { sym, .. } => (self.w.syms[sym].span, self.w.unknown_global(sym)),
                    _ => continue,
                },
                NodeKind::Call { .. } | NodeKind::Access { .. } => {
                    let note = "functions are not called while compiling".into();
                    (span, Some(Cause { note, help: None }))
                }
                _ => {
                    open.extend(self.t.operands(n).rev());
                    continue;
                }
            };
            // Looking for all of them would say the same thing several times.
            if let Some(c) = cause {
                d = d.note(at, c.note);
                d.help.extend(c.help);
                break;
            }
        }
        self.report(d);
    }
    fn unknown_local(&mut self, l: LocalId) -> Option<Cause> {
        let v = self.t.locals[l];
        let name = self.w.name(v.name);
        if v.value.is_some() {
            return None;
        }
        Some(match (v.pass, v.init) {
            (Some(_), _) => Cause {
                note: text!("'{name}' is a parameter, and its value comes with each call"),
                help: Some(text!(
                    "make it a generic parameter, such as `let {name} : int`, if every call knows the value"
                )),
            },
            (None, None) => Cause {
                note: text!("'{name}' can change while the function runs"),
                help: Some(text!("declare '{name}' with 'const' if it never changes")),
            },
            (None, Some(_)) => Cause {
                note: text!("the value of '{name}' is calculated when the function runs"),
                help: None,
            },
        })
    }
    /// Reports a value that decides something before generic arguments and other modules are known. `what` needs it.
    pub(crate) fn not_known_here(&mut self, code: u32, e: ExprId, value: TermId, what: &str) {
        let on = match self.w.terms.is_late(value) {
            true => "a constant of another module",
            false => "generic arguments",
        };
        let at = self.ast.expr_spans[e];
        self.error(code, at, text!("{what} cannot depend on {on}"));
    }
}

impl World {
    fn unknown_global(&mut self, s: Sym) -> Option<Cause> {
        let name = self.sym_name(s);
        let fixed = || Some(text!("a 'static const' variable has a value that is known"));
        Some(match () {
            _ if self.is_specialized(s) => Cause {
                note: text!("the host sets '{name}' when it makes a pipeline, which is later"),
                help: fixed(),
            },
            _ if self.has(s, flag::SHARED) => Cause {
                note: text!("'{name}' is memory that the threads of a group share"),
                help: fixed(),
            },
            _ if !self.has(s, flag::STATIC) => Cause {
                note: text!("the host sets '{name}' when the shader runs"),
                help: fixed(),
            },
            _ if !self.is_constant(s) => Cause {
                note: text!("'{name}' can change while the shader runs"),
                help: Some(text!(
                    "declare '{name}' with 'static const' if it never changes"
                )),
            },
            _ => Cause {
                note: text!("the value of '{name}' is calculated when the shader runs"),
                help: None,
            },
        })
    }
}
