//! `static_assert`.

use crate::Expansion;
use crate::func::{Copying, Replace};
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
    why: Text,
    /// Which generic arguments the function around it has.
    copy: Option<Text>,
}

impl Assertion {
    pub fn fails(&self) -> Diag {
        fails(self.at, &self.why, self.copy.as_ref())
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

fn fails(at: Span, why: &str, copy: Option<&Text>) -> Diag {
    let what = "this static assertion does not hold";
    let d = Diag::error(
        41400,
        at,
        match why {
            "" => text!("{what}"),
            why => text!("{what}: {why}"),
        },
    );
    match copy {
        Some(copy) => d.here(copy.clone()),
        None => d,
    }
}

impl Expansion {
    /// The assertions that nobody has judged. The program calls their functions until these calls are removed.
    pub fn assertions(&mut self) -> List<Assertion> {
        core::mem::take(&mut self.assertions)
    }
    fn assertion(&mut self, name: Name, condition: Span, why: Text, copy: Option<Text>) -> FuncId {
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
            why,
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
            Some(&Const::String(n)) => Text::from(self.w.name(n)),
            _ => Text::new(),
        };
        match constant(args[0]) {
            Some(Const::Scalar(_, 0)) => {
                let copy = self.x.copy_here(self.w);
                self.w.diags.push(fails(self.x.at, &why, copy.as_ref()));
            }
            Some(Const::Scalar(..)) => {}
            _ => {
                let from = c.out.def(args[0]).map(|d| c.out.body().insts[d].loc);
                let from = from.filter(|_| self.outside.is_none());
                let condition = from.map_or(self.x.at, |at| self.w.sources.token(at));
                let name = self.w.names.add("static_assert");
                let copy = self.x.copy_here(self.w);
                let func = self.x.assertion(name, condition, why, copy);
                c.out.emit(Op::Call, func.0, &args[..1], &[]);
            }
        }
    }
}
