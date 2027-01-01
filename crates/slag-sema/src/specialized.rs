//! Constants that the host sets when it makes a pipeline, and the numbers by which it finds them and the parameters.

use crate::check::Fx;
use crate::glsl::ray_attribute;
use crate::world::*;
use slag_base::{Diag, List, text};
use slag_ir::{Scalar, Sym, TermId};
use slag_syntax::{Ast, DeclId, Expr, ExprId, ModKind, Modifier, Word};

/// The words that give the host a number. An attribute has them behind `vk::`, and `layout(...)` as they are.
const NUMBERED: [&str; 7] = [
    "binding",
    "constant_id",
    "index",
    "input_attachment_index",
    "location",
    "offset",
    "set",
];

impl World {
    /// The words at a variable that let the host set it when it makes a pipeline.
    pub(crate) fn specializer<'a>(&self, ast: &'a Ast, d: DeclId) -> Option<&'a Modifier> {
        let a = &self.attrs;
        ast.mods(d).iter().find(|m| match m.kind {
            ModKind::Attribute => m.name == a.constant_id || m.name == a.specialization,
            ModKind::Layout => m.name == a.glsl_constant_id,
            _ => false,
        })
    }
    /// The word at a variable that lets the host pass it as push constants.
    pub(crate) fn pusher<'a>(&self, ast: &'a Ast, d: DeclId) -> Option<&'a Modifier> {
        let a = &self.attrs;
        ast.mods(d).iter().find(|m| match m.kind {
            ModKind::Attribute => m.name == a.push_constant,
            ModKind::Layout => m.name == a.glsl_push_constant,
            _ => false,
        })
    }
    /// Whether the host can set a variable when it makes a pipeline. It is not a parameter then, and never changes.
    pub fn is_specialized(&self, s: Sym) -> bool {
        self.kind(s) == Kind::Global
            && !self.has(s, flag::STATIC | flag::SHARED)
            && self.owner(s).is_none()
            && self
                .specializer(&self.ast_of(s), self.syms[s].decl)
                .is_some()
    }
    /// The number that the source gives to a specialization constant.
    pub fn constant_number(&mut self, s: Sym) -> Res<Option<u32>> {
        let ast = self.ast_of(s);
        let Some(m) = self.specializer(&ast, self.syms[s].decl) else {
            return Ok(None);
        };
        Ok(self.numbers(s, &ast, m)?.first().copied())
    }
    /// The numbers that an attribute or a part of `layout(...)` gives to the host. `s` is the declaration around it.
    ///
    /// One that is not known has been reported and is 0 here.
    pub(crate) fn numbers(&mut self, s: Sym, ast: &Ast, m: &Modifier) -> Res<List<u32>> {
        let mut out = List::new();
        let name = self.names.get(m.name);
        let word = match m.kind {
            ModKind::Attribute => name.strip_prefix("vk::"),
            ModKind::Layout => Some(name),
            _ => None,
        };
        if !word.is_some_and(|w| NUMBERED.contains(&w)) && ray_attribute(name).is_none() {
            return Ok(out);
        }
        // Like upstream, nobody looks at those that are too many.
        let most = if name == "vk::binding" { 2 } else { 1 };
        for &e in ast.args(m.args).iter().take(most) {
            out.push(match ast.exprs[e] {
                Expr::Int(n, ..) => n as u32,
                _ => self.fact(|w| w.number_at(s, e))?,
            });
        }
        Ok(out)
    }
    fn number_at(&mut self, s: Sym, e: ExprId) -> Res<u32> {
        let mut fx = Fx::for_decl(self, s)?;
        let v = fx.constant(e, TermId::scalar(Scalar::I32))?;
        if let Some(n) = fx.w.terms.as_int(v) {
            return Ok(n as u32);
        }
        if !v.is_error() {
            fx.not_known_here(39999, e, v, "a number that the host uses");
        }
        Ok(0)
    }
    /// Looks at the numbers of a declaration and of its parameters.
    pub(crate) fn check_numbers(&mut self, s: Sym, ast: &Ast, d: DeclId) -> Res<()> {
        let params = ast.members(ast.decls[d].params).iter();
        for &d in [&d].into_iter().chain(params) {
            for m in ast.mods(d) {
                self.numbers(s, ast, m)?;
            }
        }
        Ok(())
    }
    /// Reports a variable that a host cannot set when it makes a pipeline.
    pub(crate) fn check_specialized(&mut self, s: Sym, ty: TermId) {
        let ast = self.ast_of(s);
        let (d, span) = (self.syms[s].decl, self.syms[s].span);
        let pushed = self.pusher(&ast, d);
        let special = self.specializer(&ast, d);
        let name = text!("{}", self.sym_name(s));
        if let Some(m) = special
            && ty.as_scalar().is_none()
            && self.is_enum(ty).is_none()
            && !self.terms.has_error(ty)
        {
            let at = self.mark_span(m);
            let t = self.show(ty);
            let d = Diag::error(
                31218,
                at,
                text!("'{name}' has the type '{t}', but a specialization constant is one number"),
            );
            self.diags.push(d.help(
                "use a scalar or an enum, and write one constant for each number of a larger value",
            ));
        }
        if let (Some(m), Some(_)) = (special, pushed) {
            let d = Diag::error(
                31220,
                span,
                text!("'{name}' is a push constant and a specialization constant at the same time"),
            );
            self.diags.push(
                d.help("a push constant can change with each draw call, a specialization constant only with the pipeline: remove one of the two attributes")
                    .label(m.span, "a specialization constant"),
            );
        }
        if special.or(pushed).is_some() && self.has(s, flag::STATIC) {
            let what = match special {
                Some(_) => "a specialization constant",
                None => "a push constant",
            };
            let d = match ast.has(d, Word::Static) && !ast.is_inferred(d) {
                true => Diag::error(
                    31219,
                    span,
                    text!("the host sets '{name}', which is {what}, so it cannot be 'static'"),
                )
                .help("remove 'static'"),
                // Upstream overlooks the attribute here.
                false => Diag::warning(
                    31219,
                    span,
                    text!("the shader sets '{name}' itself, so it is not {what}"),
                )
                .help("remove the attribute, or let the host set the variable by removing the word that makes it 'static'"),
            };
            self.diags.push(d);
        }
    }
    /// Reports a value that a push constant has in the source, because nobody would ever see it.
    ///
    /// Upstream overlooks it where the value also says the type.
    pub(crate) fn check_pushed(&mut self, s: Sym) -> Res<()> {
        let ast = self.ast_of(s);
        let data = &self.syms[s];
        let d = data.decl;
        let Some(init) = ast.decls[d].init else {
            return Ok(());
        };
        // Outside of GLSL files, these words have their own message about the value, and one about both attributes is enough, too.
        let is_told = self.specializer(&ast, d).is_some()
            || !self.units[data.unit].options.glsl
                && [Word::Const, Word::ConstExpr, Word::Uniform]
                    .into_iter()
                    .any(|w| ast.has(d, w));
        // A buffer is no value, so the conversion to its type has failed already.
        if is_told || self.pushed_buffer(s)?.is_none() {
            return Ok(());
        }
        let number = match ast.exprs[init] {
            Expr::List { .. } => 30513,
            _ => 30019,
        };
        let name = text!("{}", self.sym_name(s));
        let what = text!(
            "'{name}' is a push constant that the host sets, so it cannot have an initial value"
        );
        let d = match ast.is_inferred(d) {
            false => Diag::error(number, self.syms[s].span, what).help("remove the value"),
            true => {
                let what = text!(
                    "'{name}' is a push constant that the host sets, so its initial value does nothing"
                );
                Diag::warning(number, self.syms[s].span, what)
                    .help("write the type of the variable, and remove the value")
            }
        };
        self.diags.push(d);
        Ok(())
    }
}
