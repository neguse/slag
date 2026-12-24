//! `static_assert`.

use crate::Expansion;
use crate::disputed::Copied;
use crate::func::{Copying, Replace, name_of_function};
use slag_base::{Diag, List, Name, Span, Text, text};
use slag_ir::*;

/// An assertion whose condition is no constant here. Simplifying the program can tell what it is.
#[derive(Clone, Debug)]
pub struct Assertion {
    /// The function that is called with the condition in its place. It does nothing.
    pub func: FuncId,
    at: Span,
    /// What the condition comes from.
    condition: Span,
    claim: Claim,
    /// Which generic arguments the function around it has.
    copy: Option<Copied>,
}

/// What an assertion is about.
#[derive(Clone, Debug)]
enum Claim {
    /// `static_assert`, with the reason that the program gives.
    Written {
        why: Option<Text>,
        /// The function that it is in, if that is not one of the user.
        library: Option<Text>,
    },
    /// Reading the value of an optional says that there is one.
    HasValue(Text),
}

impl Assertion {
    pub fn fails(&self) -> Diag {
        fails(self.at, &self.claim, self.copy.as_ref())
    }
    /// Whether it is a mistake that nobody knows the condition when the program is compiled.
    pub fn must_be_known(&self) -> bool {
        matches!(self.claim, Claim::Written { .. })
    }
    pub fn is_unknown(&self) -> Diag {
        Diag::error(
            41402,
            self.condition,
            "the condition of a static assertion is not known when the program is compiled",
        )
        .help("use constants in it, parameters that are 'constexpr', and functions with '[ForceInline]'")
    }
}

fn fails(at: Span, claim: &Claim, copy: Option<&Copied>) -> Diag {
    let what = "this static assertion does not hold";
    let d = match claim {
        Claim::Written { why: None, .. } => Diag::error(41401, at, what)
            .help("write the reason as a text between quotes, so that this message can show it"),
        Claim::Written { why: Some(why), .. } if why.is_empty() => Diag::error(41400, at, what),
        Claim::Written { why: Some(why), .. } => Diag::error(41400, at, text!("{what}: {why}")),
        Claim::HasValue(ty) => Diag::error(
            41027,
            at,
            text!("this '{ty}' is always 'none' here, so it has no value to read"),
        )
        .help("give it a value first, or read it only inside of 'if (let value = ...)'"),
    };
    // The place is that of the call, where nobody sees an assertion.
    let d = match claim {
        Claim::Written {
            library: Some(name),
            ..
        } => d.note(
            at,
            text!("the assertion is in the library's '{name}', which this uses"),
        ),
        _ => d,
    };
    match copy {
        Some(copy) => copy.explain(d),
        None => d,
    }
}

impl Expansion {
    /// The assertions that nobody has judged. The program calls their functions until these calls are removed.
    pub fn assertions(&mut self) -> List<Assertion> {
        core::mem::take(&mut self.assertions)
    }
    fn assertion(
        &mut self,
        name: Name,
        condition: Span,
        claim: Claim,
        copy: Option<Copied>,
    ) -> FuncId {
        let bool = self.module.types.scalar(Scalar::Bool);
        let result = self.void();
        let mut body = Builder::new(&[bool]);
        body.emit(Op::Return, 0, &[], &[]);
        let func = self.module.funcs.push(Func {
            name,
            params: List::from([Param {
                variable: None,
                name,
                mode: Mode::In,
                io: None,
                note: None,
                patch: None,
                port: None,
            }]),
            result,
            result_io: None,
            body: body.finish(),
            inline: Inline::Free,
            span: self.at,
        });
        self.assertions.push(Assertion {
            func,
            at: self.at,
            condition,
            claim,
            copy,
        });
        func
    }
}

impl Replace<'_> {
    /// The condition can depend on generic arguments, so it is known here at the earliest.
    pub(crate) fn check_assertion(&mut self, c: &mut Copying<'_>, args: &[Val]) {
        let constant = |v: Val| v.as_const().map(|c| self.x.module.consts.get(c));
        let why = match args.get(1).copied().and_then(constant) {
            Some(&Const::String(n)) => Some(Text::from(self.w.name(n))),
            _ => None,
        };
        let library = self.x.owner.filter(|_| self.outside.is_some());
        let claim = Claim::Written {
            why,
            library: library.map(|t| name_of_function(self.w, t)),
        };
        match constant(args[0]) {
            // Simplifying the program can still show that it never gets into the branch.
            Some(Const::Scalar(_, 0)) if !c.out.is_in_branch() => {
                let copy = self.x.copy_here(self.w);
                self.w.diags.push(fails(self.x.at, &claim, copy.as_ref()));
            }
            Some(Const::Scalar(_, 1..)) => {}
            _ => {
                let from = c.out.def(args[0]).map(|d| c.out.body().insts[d].loc);
                let from = from.filter(|_| self.outside.is_none());
                let condition = from.map_or(self.x.at, |at| self.w.sources.token(at));
                let name = self.w.names.add("static_assert");
                let copy = self.x.copy_here(self.w);
                let func = self.x.assertion(name, condition, claim, copy);
                c.out.emit(Op::Call, func.0, &args[..1], &[]);
            }
        }
    }
    /// Whether a value in the program before expansion can be an optional. For a constant, only its type after expansion says so.
    pub(crate) fn reads_optional(&self, src: &Body<Generic>, v: Val) -> bool {
        match v.as_value() {
            Some(v) => self.w.optional_content(src.values[v]).is_some(),
            None => true,
        }
    }
    /// Whether a function of the library gave the value that an instruction reads.
    fn is_from_library(&self, src: &Body<Generic>, reader: InstId, v: Val) -> bool {
        let gives = |i: &InstId| {
            let mut results = src.insts[*i].results.iter();
            results.any(|r| v.as_value() == Some(r))
        };
        let maker = (0..reader.0).rev().map(InstId).find(gives);
        let call = maker.map(|i| &src.insts[i]).filter(|i| i.op == Op::Call);
        call.is_some_and(|i| match self.w.terms.get(TermId(i.data)) {
            Term::Ref { sym, .. } => self.w.is_library(sym),
            _ => false,
        })
    }
    /// Reading the value of an optional is a mistake where it is always `none`.
    ///
    /// Only simplifying the program can tell, so this becomes an assertion that may stay unknown.
    pub(crate) fn check_optional_value(&mut self, c: &mut Copying<'_>, id: InstId) {
        let src = c.src;
        let read = src.args(id)[0];
        // `if (let x = ...)` reads the value too, but looks at the flag before anything uses it.
        let asks_first = src.insts.get(InstId(id.0 + 1)).is_some_and(|next| {
            next.op == Op::Field && next.data == 1 && src.args(InstId(id.0 + 1))[0] == read
        });
        if asks_first || self.is_derivative {
            return;
        }
        let v = c.vals(src.args(id), self)[0];
        let from = self.val_type(c, v);
        let Type::Struct(s) = self.x.module.types.get(from) else {
            return;
        };
        let Some(&of) = self.x.optionals.get(&s) else {
            return;
        };
        let done = self.x.finish_structs(self.w);
        if self.caught(done).is_none() {
            return;
        }
        // Slang compiles a function of the program that never finds a resource, and the ways of the resources say more about it.
        if self.x.holds_handle(from) && !self.is_from_library(src, id, read) {
            return;
        }
        let has = match self.optional_pointer(from) {
            Some(content) => self.has_pointer(c, v, content),
            None => {
                let flag = self.x.module.types.scalar(Scalar::Bool);
                c.out.val(Op::Field, 1, &[v], flag)
            }
        };
        let ty = self.w.show(of);
        let name = self.w.names.add("has_value");
        let copy = self.x.copy_here(self.w);
        let at = self.x.at;
        let func = self.x.assertion(name, at, Claim::HasValue(ty), copy);
        c.out.emit(Op::Call, func.0, &[has], &[]);
    }
}
