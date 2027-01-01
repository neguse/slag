//! Attributes that a program declares itself: `[Color(1)]` is a value of the struct `ColorAttribute`.
//!
//! They change nothing in the code. The host gets them with the reflection.

use crate::attributes::{Computed, is_built_in, meant_by};
use crate::check::Fx;
use crate::convert::Site;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Span, Text, text};
use slag_ir::{Attr, AttrArg, Op, Scalar, Sym, Term, TermId};
use slag_syntax::{DeclId, DeclKind, ExprId, ModKind, Modifier};

/// What an attribute can stand at.
#[derive(Clone, Copy)]
enum Target {
    Struct,
    Var,
    Function,
    Param,
}

impl Target {
    /// Reads a value of `_AttributeTargets` in the library.
    fn from_value(n: i64) -> Option<Target> {
        Some(match n {
            1 => Target::Struct,
            2 => Target::Var,
            4 => Target::Function,
            8 => Target::Param,
            _ => return None,
        })
    }
    fn is(self, kind: DeclKind) -> bool {
        match self {
            Target::Struct => kind == DeclKind::Struct,
            // A buffer with braces declares a variable too.
            Target::Var => matches!(
                kind,
                DeclKind::Var
                    | DeclKind::Let
                    | DeclKind::CBuffer
                    | DeclKind::TBuffer
                    | DeclKind::Block
            ),
            Target::Function => kind == DeclKind::Func,
            Target::Param => kind == DeclKind::Param,
        }
    }
}

impl World {
    /// The attributes that the program declares itself before a declaration, for the host.
    ///
    /// `d` is the declaration of `s` or, for a parameter, that of the parameter of `s`.
    /// One with a mistake is left out, because it is reported when the declaration is checked.
    pub fn own_attributes(&mut self, s: Sym, d: DeclId) -> Res<List<Attr>> {
        let ast = self.ast_of(s);
        let mut out = List::new();
        let data = self.syms[s];
        if data.flags & flag::LIBRARY != 0 {
            return Ok(out);
        }
        let scope = if data.decl == d { data.parent } else { s };
        for m in ast.mods(d) {
            if m.kind != ModKind::Attribute || is_built_in(self.name(m.name)) {
                continue;
            }
            let attr = self.fact(|w| {
                let mut fx = Fx::for_attributes(w, data.unit, scope)?;
                fx.quiet = true;
                let kind = Some(ast.decls[d].kind);
                fx.own_attribute(kind, 0, m, Span::NONE)
            })?;
            out.extend(attr);
        }
        Ok(out)
    }
}

impl<'w> Fx<'w> {
    /// For attributes of what is declared in a scope.
    pub(crate) fn for_attributes(w: &'w mut World, unit: UnitId, scope: Sym) -> Res<Fx<'w>> {
        let cx = w.generics(scope)?;
        let mut fx = Fx::for_scope(w, unit, scope);
        fx.cx = cx;
        fx.quiet = false;
        Ok(fx)
    }
}

impl Fx<'_> {
    /// Checks an attribute whose arguments are calculated.
    pub(crate) fn check_computed(&mut self, d: DeclId, c: Computed) -> Res<()> {
        let m = &c.attribute;
        let place = self.w.name_of_attribute(m).1;
        match self.w.name(m.name) {
            USAGE => self.check_usage(d, m, place),
            "KnownBuiltin" => self.check_computed_role(m),
            _ => self.other_attribute(Some(self.ast.decls[d].kind), c.here, m, place),
        }
    }
    /// Checks `[__AttributeUsage]` at a struct of this scope.
    ///
    /// `place` is that of its name.
    pub(crate) fn check_usage(&mut self, d: DeclId, m: &Modifier, place: Span) -> Res<()> {
        let is_generic =
            !self.ast.decls[d].generics.is_empty() || self.w.generics_len(self.scope)? > 0;
        let found = if is_generic {
            Diag::error(31125, place, "a generic struct cannot be an attribute")
                .help("write a struct for each attribute that the program needs")
        } else {
            let v = self.usage(m)?;
            if v.is_error() || self.target(v).is_some() {
                return Ok(());
            }
            Diag::error(
                31120,
                place,
                "'[__AttributeUsage]' names what the attribute can stand at",
            )
            .help("write '_AttributeTargets.Struct', '.Var', '.Function' or '.Param'")
        };
        self.report(found);
        Ok(())
    }
    /// The value that `[__AttributeUsage]` gives.
    fn usage(&mut self, m: &Modifier) -> Res<TermId> {
        let ast = self.ast.clone();
        match ast.args(m.args) {
            &[e] => self.constant(e, TermId::scalar(Scalar::I32)),
            _ => Ok(TermId::ERROR),
        }
    }
    fn target(&self, usage: TermId) -> Option<Target> {
        self.w.terms.as_int(usage).and_then(Target::from_value)
    }
    /// Reads an attribute that the compiler does not know, at a declaration of this kind or before a statement.
    ///
    /// `place` is that of its name, and `here` is as for [`Fx::other_attribute`].
    pub(crate) fn own_attribute(
        &mut self,
        kind: Option<DeclKind>,
        here: u16,
        m: &Modifier,
        place: Span,
    ) -> Res<Option<Attr>> {
        let name = Text::from(self.w.name(m.name));
        let Some((s, targets)) = self.attribute_struct(&name)? else {
            let d = Diag::warning(
                31000,
                place,
                text!("there is no attribute '{name}', so it is ignored"),
            );
            if let Some(meant) = meant_by(&name, self.w.sources.text(place), here) {
                let help = text!("did you mean '{meant}'?");
                self.report(d.help(help).fix(place, meant));
                return Ok(None);
            }
            let help = match name.contains("::") {
                true => crate::instruction::instead_of(&name)
                    .unwrap_or("remove it")
                    .into(),
                false if crate::nodes::is_attribute(&name) => crate::nodes::IMPORT.into(),
                false => text!(
                    "remove it, or declare it as '[__AttributeUsage(...)] struct {name}Attribute'"
                ),
            };
            self.report(d.help(help));
            return Ok(None);
        };
        if self.notes() {
            self.note_struct(s, place)?;
        }
        let declared = self.w.syms[s].span;
        let theirs = self.w.ast_of(s);
        let fields = self.w.children_of(s).iter().copied();
        let fields: List<Sym> = fields
            .filter(|&f| self.w.kind(f) == Kind::Field && !self.w.has(f, flag::STATIC))
            .collect();
        let ast = self.ast.clone();
        let args = ast.args(m.args);
        let value_of = |w: &World, f: Sym| theirs.decls[w.syms[f].decl].init;
        let given = fields.iter().skip(args.len());
        if given.clone().any(|&f| value_of(self.w, f).is_none()) || args.len() > fields.len() {
            let s = if fields.len() == 1 { "" } else { "s" };
            let what = text!(
                "the number of arguments of '[{name}]' is {}, but its struct has {} field{s}",
                args.len(),
                fields.len()
            );
            let code = if args.len() > fields.len() {
                39999
            } else {
                31001
            };
            let d = Diag::error(code, place, what)
                .label(declared, "the attribute is declared here")
                .help("write a value for each field of the struct");
            self.report(d);
            return Ok(None);
        }
        if !targets.iter().any(|t| kind.is_some_and(|k| t.is(k))) {
            let d = Diag::error(31002, place, text!("'[{name}]' has no meaning here"))
                .label(declared, "the attribute is declared here")
                .help("its '[__AttributeUsage]' says what it can stand at");
            self.report(d);
            return Ok(None);
        }
        let mut values = List::new();
        for (&e, &f) in args.iter().zip(&fields) {
            let ty = self.w.type_of(f)?;
            values.push(self.attribute_value(e, ty)?);
        }
        for &f in fields.iter().skip(args.len()) {
            let ty = self.w.type_of(f)?;
            let Some(e) = value_of(self.w, f) else {
                continue;
            };
            // A mistake in it is reported where the field is declared.
            let mut fx = Fx::for_decl(self.w, f)?;
            fx.quiet = true;
            values.push(fx.attribute_value(e, ty)?);
        }
        Ok(Some(Attr {
            name: m.name,
            args: values,
        }))
    }
    /// The struct that declares an attribute, and what the attribute can stand at.
    fn attribute_struct(&mut self, name: &str) -> Res<Option<(Sym, List<Target>)>> {
        let full = self.w.names.add(&text!("{name}Attribute"));
        let Err(found) = self.lookup(full, Span::NONE)? else {
            return Ok(None);
        };
        // Nothing says which of several is meant.
        let [one] = &found[..] else {
            return Ok(None);
        };
        let s = one.sym;
        if self.w.kind(s) != Kind::Struct || self.w.generics_len(s)? > 0 {
            return Ok(None);
        }
        let theirs = self.w.ast_of(s);
        let mut targets = List::new();
        for m in theirs.mods(self.w.syms[s].decl) {
            if m.kind == ModKind::Attribute && self.w.name(m.name) == USAGE {
                let SymData { unit, parent, .. } = self.w.syms[s];
                let mut fx = Fx::for_attributes(self.w, unit, parent)?;
                // A mistake in it is reported where the struct is declared.
                fx.quiet = true;
                let usage = fx.usage(m)?;
                targets.extend(fx.target(usage));
            }
        }
        Ok((!targets.is_empty()).then_some((s, targets)))
    }
    /// What the host gets for an argument.
    fn attribute_value(&mut self, e: ExprId, ty: TermId) -> Res<AttrArg> {
        if self.w.is_countable(ty) {
            let v = self.constant(e, ty)?;
            let known = self.w.terms.as_int(v);
            if known.is_none() && !v.is_error() {
                self.not_known_here(39999, e, v, "a number that the host uses");
            }
            return Ok(known.map_or(AttrArg::Other, AttrArg::Int));
        }
        let n = self.value_for(e, ty)?;
        let n = self.convert(n, ty, Site::Implicit)?;
        if self.is_error(n) {
            return Ok(AttrArg::Other);
        }
        let text = match self.t.nodes[n].kind {
            NodeKind::Const(v) => match self.w.terms.get(v) {
                Term::Text(text) => Some(text),
                _ => None,
            },
            _ => None,
        };
        Ok(match text {
            Some(text) => AttrArg::String(text),
            None => (self.written_number(n)?).map_or(AttrArg::Other, AttrArg::Float),
        })
    }
    /// The value of a number with a fraction, in the forms that people write as an argument.
    ///
    /// Everywhere else the checker calculates with whole numbers only.
    pub(crate) fn written_number(&mut self, n: NodeId) -> Res<Option<f64>> {
        let Node { kind, ty, .. } = self.t.nodes[n];
        if self.w.is_countable(ty) {
            let v = self.fold(n)?;
            return Ok(v.and_then(|v| self.w.terms.as_int(v)).map(|n| n as f64));
        }
        let Some(s) = ty.as_scalar() else {
            return Ok(None);
        };
        let x = match kind {
            NodeKind::Const(v) => match self.w.terms.get(v) {
                Term::Value { bits, .. } => Some(s.float_value(bits)),
                _ => None,
            },
            NodeKind::Cast(a) => self.written_number(a)?,
            NodeKind::Op {
                op: Op::Neg, args, ..
            } => self.written_number(self.t.args(args)[0])?.map(|x| -x),
            _ => None,
        };
        Ok(x.map(|x| s.float_value(s.float_bits(x))))
    }
}

/// The attribute that makes a struct an attribute.
pub(crate) const USAGE: &str = "__AttributeUsage";
