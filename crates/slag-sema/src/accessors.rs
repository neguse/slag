//! What accessors may take, besides what the property or the subscript around them already gives them.

use crate::check::Fx;
use crate::query::pass_of;
use crate::world::*;
use slag_base::{Diag, Text, text};
use slag_ir::{Pass, Sym};
use slag_syntax::{Ast, DeclId, Expr, Word};

impl World {
    /// Checks the parameters that an accessor has written behind its name.
    pub(crate) fn check_accessor_params(&mut self, s: Sym) -> Res<()> {
        if self.is_unwritten(s) || self.has(s, flag::LIBRARY) {
            return Ok(());
        }
        let ast = self.ast_of(s);
        let params = ast.members(self.decl(s).params);
        let word = text!("{}", self.sym_name(s));
        if self.kind(s) != Kind::Set {
            if !params.is_empty() {
                let d = Diag::error(
                    31112,
                    self.syms[s].span,
                    text!("only 'set' can have a parameter, but '{word}' has one"),
                );
                let d = d.label(ast.decls[params[0]].name_span, "this has no meaning");
                self.diags
                    .push(d.help(text!("write '{word}' without parentheses")));
            }
            return Ok(());
        }
        let Some(&value) = params.first() else {
            return Ok(());
        };
        if let Some(&more) = params.get(1) {
            let d = Diag::error(
                31108,
                ast.decls[more].name_span,
                "'set' has only one parameter, which is the new value",
            );
            self.diags.push(d.help("remove the other parameters"));
        }
        self.check_set_value(s, &ast, value)
    }
    /// The parameter of `set` gets what is assigned, so nothing about it is up to its declaration but the name.
    fn check_set_value(&mut self, s: Sym, ast: &Ast, value: DeclId) -> Res<()> {
        let d = ast.decls[value];
        let name = text!("{}", self.name(d.name));
        if let Some(e) = d.ty.filter(|&e| ast.exprs[e] != Expr::InferredType) {
            let outer = self.sig(self.syms[s].parent)?;
            let wanted = self.sig_table[outer].result;
            let has = Fx::for_decl(self, s)?.value_type(e)?;
            let is_known = !has.is_error() && !wanted.is_error();
            if is_known && !self.same_type(has, wanted) {
                let cx = self.generics(s)?;
                let (has, wanted) = (self.show_there(cx, has), self.show_there(cx, wanted));
                let what = text!(
                    "the parameter '{name}' of 'set' has the type '{has}', but what it sets is a '{wanted}'"
                );
                let help = text!("give it the type '{wanted}', or write only '{name}'");
                self.diags
                    .push(Diag::error(31109, d.name_span, what).help(help));
            }
        }
        if let Some(e) = d.init {
            let d = Diag::error(
                31163,
                ast.expr_tokens[e],
                text!("the parameter '{name}' of 'set' cannot have a default"),
            );
            self.diags
                .push(d.help("remove it, because an assignment always gives the value"));
        }
        if let Some(word) = written_back(ast, value) {
            let d = Diag::error(
                31164,
                d.name_span,
                text!("the parameter '{name}' of 'set' cannot be '{word}'"),
            );
            let why = match pass_of(ast.mods(value)) {
                Pass::ConstRef => "what is assigned does not have to be in a variable",
                _ => "nobody reads what 'set' leaves in the value",
            };
            self.diags
                .push(d.help(text!("remove '{word}', because {why}")));
        }
        Ok(())
    }
    /// Whether an index of a subscript is declared in a way that `check_index_params` refuses.
    pub(crate) fn has_wrong_index(&self, s: Sym) -> bool {
        let ast = self.ast_of(s);
        let params = ast.members(self.decl(s).params);
        params.iter().any(|&p| written_back(&ast, p).is_some())
    }
    /// The index of a subscript is any value, so there may be nothing that could be changed.
    pub(crate) fn check_index_params(&mut self, s: Sym) {
        if self.has(s, flag::LIBRARY) {
            return;
        }
        let ast = self.ast_of(s);
        for &p in ast.members(self.decl(s).params) {
            let Some(word) = written_back(&ast, p) else {
                continue;
            };
            let d = ast.decls[p];
            let what: Text = text!(
                "the parameter '{}' of a subscript cannot be '{word}'",
                self.name(d.name)
            );
            let help = text!("remove '{word}', because an index may be any value");
            self.diags
                .push(Diag::error(31165, d.name_span, what).help(help));
        }
    }
}

/// How a parameter is passed, if that is not only a value for the function.
fn written_back(ast: &Ast, p: DeclId) -> Option<&'static str> {
    match pass_of(ast.mods(p)) {
        Pass::In => None,
        Pass::ConstRef if ast.has(p, Word::RefReadOnly) => Some("__ref_readonly"),
        Pass::ConstRef if ast.has(p, Word::Ref) => Some("const __ref"),
        Pass::ConstRef => None,
        Pass::Out if ast.has(p, Word::RefWriteOnly) => Some("__ref_writeonly"),
        pass => Some(pass.text().trim_end()),
    }
}
