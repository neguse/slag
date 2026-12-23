//! Checks the words before a declaration.

use crate::world::*;
use slag_base::{Diag, Name, Span, Text, text};
use slag_ir::{Cap, Need, Sym};
use slag_syntax::{Ast, DeclId, DeclKind, Expr, ModKind, Modifier, Word};

impl World {
    /// Reports modifiers that say where a value is or how it is passed. A field is where its struct is.
    pub(crate) fn check_field_modifiers(&mut self, field: Sym) {
        const PLACES: [Word; 4] = [Word::GroupShared, Word::Ref, Word::ConstRef, Word::Borrow];
        if self.has(field, flag::STATIC | flag::LIBRARY) {
            return;
        }
        let ast = self.ast_of(field);
        for m in ast.mods(self.syms[field].decl) {
            let Some(w) = PLACES.into_iter().find(|&w| m.kind == ModKind::Word(w)) else {
                continue;
            };
            self.diags.push(
                Diag::error(
                    31201,
                    m.span,
                    text!("the modifier '{}' is not allowed at a field", w.text()),
                )
                .help("a pointer such as 'T*' can refer to a value that is somewhere else")
                .fix(m.span, ""),
            );
        }
    }
    /// Reports modifiers that do not do what they say at this declaration.
    pub(crate) fn check_modifiers(&mut self, unit: UnitId, ast: &Ast, d: DeclId) {
        if self.modules[self.units[unit].module].library {
            return;
        }
        for m in ast.mods(d) {
            let found = match (m.kind, &ast.decls[d].kind) {
                (ModKind::Attribute, _) => {
                    if m.name == self.attrs.require {
                        self.check_require(ast, m);
                    } else if m.name == self.attrs.shader {
                        self.check_stage(ast, m);
                    }
                    continue;
                }
                (ModKind::Word(Word::ConstExpr), DeclKind::Param) => continue,
                (ModKind::Word(Word::ConstExpr), DeclKind::Var | DeclKind::Let) => {
                    Diag::warning(31227, m.span, "'constexpr' only means 'const' here")
                        .help("write 'const'")
                        .fix(m.span, "const")
                }
                (ModKind::Word(Word::ConstExpr), _) => {
                    Diag::warning(31228, m.span, "'constexpr' has no effect here")
                        .help("remove it")
                        .fix(m.span, "")
                }
                (
                    ModKind::Word(Word::Dyn),
                    DeclKind::Interface | DeclKind::Var | DeclKind::Let | DeclKind::Param,
                ) => continue,
                (ModKind::Word(Word::Dyn), _) => {
                    Diag::error(31201, m.span, "the modifier 'dyn' is not allowed here")
                        .help("write it before an interface or before the type of a variable")
                        .fix(m.span, "")
                }
                (ModKind::BitField, _) => Diag::unsupported(m.span, "fields of some bits"),
                _ => continue,
            };
            self.diags.push(found);
        }
    }
    /// Reads the names in `__require_capability a, b;`. Upstream takes no more from it either.
    pub(crate) fn check_named_capabilities(&mut self, ast: &Ast, d: DeclId) {
        for &e in ast.args(ast.decls[d].bases) {
            if let Expr::Name(name) = ast.exprs[e] {
                self.capability(name, ast.expr_spans[e]);
            }
        }
    }
    /// Reads the names in `[require(...)]`.
    fn check_require(&mut self, ast: &Ast, m: &Modifier) {
        let place = self.sources.first_word(m.span);
        let mut all = Need::default();
        let mut wrong = false;
        for &e in ast.args(m.args) {
            let span = ast.expr_spans[e];
            let Expr::Name(name) = ast.exprs[e] else {
                let d = Diag::error(36106, span, "'[require]' takes names of capabilities");
                self.diags.push(
                    d.token(ast.expr_tokens[e])
                        .help("write a name such as 'spirv' or 'sm_6_0' without quotes"),
                );
                wrong = true;
                continue;
            };
            match self.capability(name, span) {
                Some(cap) => {
                    if cap.is_internal() {
                        self.warn_internal(cap, place);
                    }
                    all = all.and(&cap.need());
                }
                None => wrong = true,
            }
        }
        if ast.args(m.args).is_empty() {
            let d = Diag::error(31001, place, "'[require]' needs the name of a capability");
            self.diags
                .push(d.help("write one, as in '[require(spirv)]'"));
        } else if all.is_impossible() && !wrong && !self.ignores_needs {
            let d = Diag::error(
                36111,
                place,
                "no target has all the capabilities of this '[require]' together",
            );
            self.diags.push(d.help(
                "write a '[require(...)]' of its own for each target: '[require(hlsl)] [require(spirv)]'",
            ));
        }
    }
    /// Finds a capability by its name in the source, and reports a name that does not exist.
    pub(crate) fn capability(&mut self, name: Name, span: Span) -> Option<Cap> {
        let written = Text::from(self.name(name));
        let found = Cap::find(&written);
        if found.is_none() {
            let d = Diag::error(36105, span, text!("there is no capability '{written}'"));
            self.diags
                .push(d.help("name a target or a version of it, such as 'spirv', 'hlsl' or 'sm_6_0', or a feature such as 'raytracing'"));
        }
        found
    }
    fn warn_internal(&mut self, cap: Cap, span: Span) {
        if self.ignores_needs {
            return;
        }
        let (name, public) = (cap.name(), cap.public_name());
        let mut d = Diag::warning(
            36113,
            span,
            text!("'{name}' is a name for the core library, and it can change"),
        );
        if Cap::find(public).is_some() {
            d = d.help(text!("write '{public}'"));
        }
        self.diags.push(d);
    }
    /// Reads the stage in `[shader("...")]`.
    fn check_stage(&mut self, ast: &Ast, m: &Modifier) {
        let place = self.sources.first_word(m.span);
        let Some(Expr::Str(name)) = ast.args(m.args).first().map(|&e| ast.exprs[e]) else {
            return;
        };
        let Some(cap) = self.capability(name, place) else {
            return;
        };
        if cap.is_internal() {
            self.warn_internal(cap, place);
        }
        if cap.need().common_stages().len() != 1 {
            let d = Diag::error(
                36116,
                place,
                text!("'{}' is no single stage", cap.public_name()),
            );
            self.diags
                .push(d.help("name one stage, such as 'vertex', 'fragment' or 'compute'"));
        }
    }
}
