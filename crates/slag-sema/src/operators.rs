//! What to say when an operator has no meaning for the types of its operands.
//!
//! The operators of the library stand for one function per type, so listing them would not help anybody.

use crate::check::Fx;
use crate::convert::{Shape, Site, is_postfix};
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Span, Text, text};
use slag_ir::{Sym, Term, TermId};

/// What the constraint is called that gives an operator to every type that a parameter can be, and to every vector with such elements.
fn promised_by(op: &str) -> [&'static str; 2] {
    match op {
        "==" | "!=" => ["IComparable", "__BuiltinType"],
        "<" | ">" | "<=" | ">=" => ["IComparable", "__BuiltinArithmeticType"],
        "&" | "|" | "^" | "~" => ["ILogical", "__BuiltinLogicalType"],
        "<<" | ">>" => ["__BuiltinIntegerType"; 2],
        "++" | "--" => ["__BuiltinArithmeticType"; 2],
        _ => ["IArithmetic", "__BuiltinArithmeticType"],
    }
}

/// Whether the operator changes its first operand, as `+=` does.
fn is_compound(op: &str) -> bool {
    op.ends_with('=') && !matches!(op, "=" | "==" | "!=" | "<=" | ">=")
}

/// Whether the operator answers a question, whatever its operands are.
fn is_question(op: &str) -> bool {
    matches!(
        op,
        "==" | "!=" | "<" | ">" | "<=" | ">=" | "!" | "&&" | "||"
    )
}

impl Fx<'_> {
    /// Whether the function is an operator between or beside its operands. A call is none, although its name looks like one.
    pub(crate) fn is_infix(&self, s: Sym) -> bool {
        self.w.is_operator(s) && self.w.syms[s].name != self.w.attrs.call
    }
    /// Whether `slangc` has a function with this name for every type of numbers.
    ///
    /// All of them take part in the choice, so when none fits, nothing says which function was meant.
    pub(crate) fn is_for_numbers(&self, s: Sym) -> bool {
        let name = self.w.sym_name(s);
        self.is_infix(s) && !matches!(name, "<<" | ">>" | "++" | "--") && !is_compound(name)
    }
    pub(crate) fn no_operator(
        &mut self,
        name: &str,
        is_behind: bool,
        args: &[NodeId],
        span: Span,
    ) -> Res<Diag> {
        let (what, help) = self.explain_operator(name, is_behind, args, span)?;
        let d = Diag::error(39999, span, what).token(self.token_of(span));
        Ok(match help {
            Some(help) => d.help(help),
            None => d,
        })
    }
    /// Says that nothing gives this operator a meaning for such values, and what to do about it.
    pub(crate) fn explain_operator(
        &mut self,
        name: &str,
        is_behind: bool,
        args: &[NodeId],
        span: Span,
    ) -> Res<(Text, Option<Text>)> {
        // The name of an interface says more than that the value has some type which fulfils it.
        let shown = |t| match self.w.terms.get(t) {
            Term::Opened { interface, .. } => interface,
            _ => t,
        };
        let types: List<TermId> = args.iter().map(|&n| shown(self.ty(n))).collect();
        let what = match types[..] {
            [a] => text!("'{name}' is not defined for '{}'", self.show(a)),
            [a, b] if a == b => text!(
                "'{name}' is not defined for two values of type '{}'",
                self.show(a)
            ),
            [a, b] => {
                let (a, b) = self.show_two(a, b);
                text!("'{name}' is not defined for '{a}' and '{b}'")
            }
            _ => text!("'{name}' is not defined for these operands"),
        };
        let mut help = None;
        if let (&[l, r], &[a, b]) = (args, &types[..]) {
            help = self.between_shapes(name, a, b);
            if a != b && help.is_none() && !is_compound(name) {
                let turned = |fx: &mut Self| fx.operator_call(name, &[r, l], span, 0);
                if !self.quiet && self.try_quietly(turned)?.is_some() {
                    let (a, b) = self.show_two(a, b);
                    help = Some(text!(
                        "it is defined the other way round, for '{b}' and '{a}'"
                    ));
                }
            }
        }
        if matches!(name, "&&" | "||") {
            for &n in args {
                if help.is_none() && self.cost_of(n, TermId::BOOL, Site::Argument)?.is_none() {
                    help = self.how_to_ask(n)?;
                }
            }
        }
        for &n in args {
            let kind = self.t.nodes[n].kind;
            if let (None, NodeKind::Overload(set)) = (&help, kind) {
                let called = self.w.sym_name(self.t.cands(set)[0].sym);
                help = Some(text!("call the function first, as in '{called}(...)'"));
            }
        }
        if help.is_none() {
            help = self.instead_of(name, is_behind, &types)?;
        }
        Ok((what, help))
    }
    /// Reports a list next to a number that cannot take the type of the number. Gives whether there was one.
    pub(crate) fn report_list(&mut self, name: &str, args: &[NodeId]) -> Res<bool> {
        let (&[l, r], false) = (args, matches!(name, "<<" | ">>")) else {
            // The amount of a shift has a type of its own.
            return Ok(false);
        };
        for (list, beside) in [(r, l), (l, r)] {
            let to = self.ty(beside);
            if self.ty(list) == TermId::INIT_LIST
                && self.w.shape(to).is_some()
                && !self.fits(list, to)?
            {
                self.convert(list, to, Site::Argument)?;
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// How to make a truth value of something that is none by itself.
    pub(crate) fn how_to_ask(&mut self, n: NodeId) -> Res<Option<Text>> {
        let t = self.ty(n);
        if self.w.optional_content(t).is_some() {
            return Ok(Some(
                "'.hasValue' says whether an optional holds something".into(),
            ));
        }
        if let Some((shape, _)) = self.w.shape(t).filter(|s| s.0 != Shape::Scalar) {
            // No function takes a vector without components.
            let is_empty = matches!(shape, Shape::Vector(n) if self.w.terms.as_int(n) == Some(0));
            return Ok((!is_empty).then(|| {
                "'all(...)' is true when every component is, and 'any(...)' when one of them is"
                    .into()
            }));
        }
        if self.w.as_array(t).is_some() {
            return Ok(Some("compare one of its elements with something".into()));
        }
        if self.w.is_opaque(t) {
            return Ok(Some("compare a value that is read from it".into()));
        }
        let Some((s, _)) = self
            .w
            .head(t)
            .filter(|(s, _)| self.w.kind(*s) == Kind::Struct && !self.w.has(*s, flag::LIBRARY))
        else {
            return Ok(None);
        };
        let written = self.w.sources.text(self.span(n));
        let written = Text::from(if is_postfix(written) { written } else { "" });
        for f in self.w.fields_of(s)? {
            let sig = self.w.type_of(f)?;
            if !self.w.is_visible(f, self.scope, self.unit)? || sig.as_scalar().is_none() {
                continue;
            }
            let asked = text!("{written}.{}", self.w.sym_name(f));
            return Ok(Some(match sig == TermId::BOOL {
                true => text!("ask one of its fields, as in '{asked}'"),
                false => text!("compare one of its fields, as in '{asked} != 0'"),
            }));
        }
        Ok(None)
    }
    /// What the program can do about numbers whose shapes do not go together.
    fn between_shapes(&self, name: &str, a: TermId, b: TermId) -> Option<Text> {
        let ((a_shape, _), (b_shape, _)) = (self.w.shape(a)?, self.w.shape(b)?);
        match (a_shape, b_shape) {
            (Shape::Matrix(..), Shape::Matrix(..) | Shape::Vector(_))
            | (Shape::Vector(_), Shape::Matrix(..))
                if name == "*" =>
            {
                Some("'mul(a, b)' is the product of matrices and vectors".into())
            }
            (Shape::Vector(n), Shape::Vector(m)) => {
                let (n, m) = (self.w.terms.as_int(n)?, self.w.terms.as_int(m)?);
                let (less, longer) = if n < m { (n, b) } else { (m, a) };
                let parts = "xyzw".get(..usize::try_from(less).ok()?)?;
                let longer = self.show(longer);
                (n != m && !parts.is_empty())
                    .then(|| text!("'.{parts}' takes the first part of the '{longer}'"))
            }
            _ => None,
        }
    }
    /// Whether an operator of the program is meant for one of these values, at whatever side it stands.
    pub(crate) fn is_about(&mut self, c: Cand, args: &[NodeId]) -> Res<bool> {
        let sig = self.w.sig(c.sym)?;
        let is_generic = self.is_unsolved(c)?;
        for i in 0..self.w.sig_table[sig].params.len() {
            let ty = self.w.sig_table[sig].params[i].ty;
            let ty = if is_generic {
                ty
            } else {
                self.w.fill(ty, c.outer)?
            };
            for &n in args {
                let is = self.ty(n);
                if self.w.shape(is).is_some() || self.is_abstract(ty) {
                    continue;
                }
                let (is, wanted) = (self.w.head(is), self.w.head(ty));
                if is.is_some_and(|(s, _)| Some(s) == wanted.map(|(s, _)| s))
                    || !is_generic && self.cost_of(n, ty, Site::Argument)?.is_some()
                {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
    /// The first operand that is no number has the most to say.
    fn instead_of(&mut self, name: &str, is_behind: bool, types: &[TermId]) -> Res<Option<Text>> {
        let counts = matches!(name, "++" | "--");
        for &t in types {
            let elem = self.w.element(t);
            let shown = self.show(elem);
            if self.is_abstract(elem) {
                return self.constraint_for(name, elem, elem != t);
            }
            if elem.as_scalar().is_some() {
                if counts {
                    return Ok(Some(text!(
                        "a '{shown}' is only 'true' or 'false', so count with an 'int'"
                    )));
                }
                continue;
            }
            let head = self.w.head(t).map(|(s, _)| s);
            if head.is_some_and(|s| self.w.kind(s) == Kind::Interface) {
                return Ok(Some(text!(
                    "two values of '{shown}' can have different types, so add a method to '{shown}' that does this"
                )));
            }
            if self.w.is_enum(t).is_some() && counts {
                let sign = if name == "++" { '+' } else { '-' };
                return Ok(Some(text!(
                    "'{shown}(int(...) {sign} 1)' is the next one of an enum"
                )));
            }
            if let Some(e) = self.w.is_enum(t) {
                let tag = self.w.tag_type(e)?;
                let tag = self.show(tag);
                return Ok(Some(text!(
                    "'{tag}(...)' is the number that stands for a '{shown}'"
                )));
            }
            if self.w.as_array(t).is_some() {
                return Ok(Some(
                    "use it on the elements of the array, one after the other".into(),
                ));
            }
            if self.w.pointee(t).is_some() {
                return Ok(Some(
                    "a '*' in front of a pointer gives the value that it leads to".into(),
                ));
            }
            if self.w.optional_content(t).is_some() {
                return Ok(Some(
                    "'.value' is what an optional holds, and '.hasValue' says whether there is something".into(),
                ));
            }
            if self.w.is_opaque(t) {
                return Ok(Some("read a value from it first".into()));
            }
            if head == Some(self.w.known.tuple) {
                return Ok(Some(
                    "use its parts, which are '._0', '._1' and so on".into(),
                ));
            }
            if !head
                .is_some_and(|s| self.w.kind(s) == Kind::Struct && !self.w.has(s, flag::LIBRARY))
            {
                continue;
            }
            if types.iter().any(|&t| self.w.terms.has_params(t)) {
                return Ok(Some(text!(
                    "declare an 'operator{name}' for '{shown}' to give it a meaning"
                )));
            }
            // An operator can only be declared outside of types, where their short names mean nothing.
            let full = |t| self.w.show_full(self.cx, t);
            let shown = full(elem);
            let result = match types {
                _ if is_question(name) => Text::from("bool"),
                // It gives the place that it has changed.
                [a, _] if is_compound(name) => full(*a),
                _ => shown.clone(),
            };
            let declared = match types {
                [_] if counts && is_behind => {
                    text!("__postfix {result} operator{name}(inout {shown} a)")
                }
                [_] if counts => text!("__prefix {result} operator{name}(inout {shown} a)"),
                [a, b] => {
                    let (a, b) = (full(*a), full(*b));
                    let pass = if is_compound(name) { "inout " } else { "" };
                    text!("{result} operator{name}({pass}{a} a, {b} b)")
                }
                _ => text!("__prefix {result} operator{name}({shown} a)"),
            };
            return Ok(Some(text!("declare '{declared}' to give it a meaning")));
        }
        Ok(None)
    }
    /// How to ask for types that have an operator.
    fn constraint_for(&mut self, op: &str, t: TermId, is_element: bool) -> Res<Option<Text>> {
        let shown = self.show(t);
        let wanted = promised_by(op)[usize::from(is_element)];
        let facets = self.w.facets(self.cx, t)?;
        let mut has = facets.iter().filter(|f| f.proof.is_some());
        if has.any(|f| self.w.sym_name(f.scope) == wanted) {
            return Ok(Some(text!(
                "both sides need the same type, as in '{shown}(...)'"
            )));
        }
        let params = &self.w.generics_table[self.cx].params;
        let is_in_interface = params.iter().any(|p| p.kind == ParamKind::This);
        Ok(match self.w.terms.get(t) {
            // Whatever fulfils an interface has to have what the interface itself is made from.
            Term::Param(i) if params[i as usize].kind == ParamKind::This => {
                let interface = self.show(params[i as usize + 1].ty);
                Some(text!(
                    "let '{interface}' inherit from '{wanted}', so that all of its types have this operator"
                ))
            }
            Term::Param(_) | Term::Proj { .. } if !is_in_interface => Some(text!(
                "ask for 'where {shown} : {wanted}', so that only types with this operator are allowed"
            )),
            Term::Proj { req, .. } if self.w.kind(req) == Kind::Assoc => {
                let name = self.w.sym_name(req);
                Some(text!(
                    "write 'associatedtype {name} : {wanted}', so that only types with this operator are allowed"
                ))
            }
            _ => None,
        })
    }
}
