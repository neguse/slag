//! What generic parameters are when nobody writes them, and the order in which they may speak of each other.

use crate::check::Fx;
use crate::infer::Infer;
use crate::world::*;
use slag_base::{Diag, List, Name, text};
use slag_ir::Sym;
use slag_syntax::{Ast, Decl, DeclKind, Expr, ExprId, Special};

/// What a generic parameter says about itself.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Says {
    Constraint,
    Default,
}

/// The names that have to be known before an expression is. The size of a type is found last, so it may be that of a parameter that comes later.
fn names_needed(ast: &Ast, e: ExprId) -> List<Name> {
    let is_measure = |&&part: &&ExprId| {
        let what = [Special::SizeOf, Special::AlignOf];
        matches!(ast.exprs[part], Expr::Special { what: w, .. } if what.contains(&w))
    };
    let parts: List<ExprId> = ast.parts_of(e).collect();
    let measures: List<ExprId> = parts.iter().filter(is_measure).copied().collect();
    let named = parts.iter().filter_map(|&part| {
        let Expr::Name(name) = ast.exprs[part] else {
            return None;
        };
        let span = ast.expr_spans[part];
        let is_inside = |&m: &ExprId| {
            ast.expr_spans[m].start <= span.start && span.end <= ast.expr_spans[m].end
        };
        (!measures.iter().any(is_inside)).then_some(name)
    });
    named.collect()
}

impl World {
    /// Whether the constraint or the default of a generic parameter names only parameters before it. What does not is reported.
    pub(crate) fn names_earlier(&mut self, s: Sym, i: usize, says: Says, e: ExprId) -> Res<bool> {
        // The library knows what it does, and some of its functions need a pack that has to come last.
        if self.has(s, flag::LIBRARY) {
            return Ok(true);
        }
        let ast = self.ast_of(s);
        let params = ast.members(ast.decls[self.syms[s].decl].generics);
        let span = ast.expr_tokens[e];
        // A constraint may speak of the parameter that it belongs to, as in `T : IComparable<T>`.
        let first = match says {
            Says::Constraint => i + 1,
            Says::Default => i,
        };
        let needed = names_needed(&ast, e);
        let later = params.iter().skip(first).map(|&p| &ast.decls[p]);
        let later: List<&Decl> = later.filter(|d| needed.contains(&d.name)).collect();
        let name = text!("{}", self.name(ast.decls[params[i]].name));
        for d in &later {
            let other = text!("{}", self.name(d.name));
            let (code, what) = match says {
                Says::Constraint => (30117, "constraint"),
                Says::Default => (30122, "default"),
            };
            let d = if d.name == ast.decls[params[i]].name {
                let message = text!("the {what} of the generic parameter '{name}' names itself");
                Diag::error(code, span, message).help("name something that is known without it")
            } else {
                let message = text!(
                    "the {what} of the generic parameter '{name}' names '{other}', which comes after it"
                );
                Diag::error(code, span, message)
                    .label(d.name_span, "declared here")
                    .help(text!("write '{other}' before '{name}'"))
            };
            self.diags.push(d);
        }
        Ok(later.is_empty())
    }
    /// Whether the default of a generic parameter can ever be used. If not, that is reported.
    pub(crate) fn can_have_default(&mut self, s: Sym, name: Name, ast: &Ast, e: ExprId) -> bool {
        if ast.decls[self.syms[s].decl].kind != DeclKind::FuncExtension
            && self.kind(s) != Kind::Extension
        {
            return true;
        }
        let name = text!("{}", self.name(name));
        let d = Diag::error(
            20104,
            ast.expr_tokens[e],
            text!("the generic parameter '{name}' of an extension cannot have a default"),
        );
        self.diags.push(d.help(
            "remove it, because what is extended always says what the generic parameters are",
        ));
        false
    }
    /// Reports defaults that break a constraint. Without that a mistake would only come up where somebody relies on them.
    pub(crate) fn check_defaults(&mut self, s: Sym) -> Res<()> {
        let ast = self.ast_of(s);
        let params = ast.members(ast.decls[self.syms[s].decl].generics);
        // A declaration without parameters of its own sees those around it, which are checked where they stand.
        if params.iter().all(|&p| ast.decls[p].init.is_none()) {
            return Ok(());
        }
        let Some((i, e)) = self.wrong_default(s)? else {
            return Ok(());
        };
        let p = params[i];
        let Some(init) = ast.decls[p].init else {
            return Ok(());
        };
        let g = self.generics(s)?;
        let name = text!("{}", self.name(ast.decls[p].name));
        let mut fx = Fx::for_decl(self, s)?;
        let why = fx.explain(g, e);
        let span = fx.token_of(ast.expr_spans[init]);
        let message =
            text!("the default of the generic parameter '{name}' does not fulfil its constraint");
        self.diags.push(Diag::error(38029, span, message).here(why));
        Ok(())
    }
    /// The first generic parameter whose default breaks a constraint whatever the others are, and what is wrong with it.
    pub(crate) fn wrong_default(&mut self, s: Sym) -> Res<Option<(usize, crate::infer::Unsolved)>> {
        let g = self.generics(s)?;
        let start = self.generics_table[g].outer as usize;
        let own = self.generics_table[g].own as usize;
        let params = self.generics_table[g].params[start..].iter().copied();
        let params: List<GenericParam> = params.collect();
        let mut infer = Infer::new(self, g);
        let mut given = List::new();
        for (i, p) in params.iter().enumerate().take(own) {
            let fits =
                |t: &slag_ir::TermId| !self.terms.has_error(*t) && !self.terms.has_params(*t);
            if let Some(t) = p.default.filter(fits) {
                infer.give(start + i, t);
                given.push(i);
            }
        }
        if given.is_empty() {
            return Ok(None);
        }
        for (k, p) in params.iter().enumerate().skip(own) {
            if !p.kind.is_proof() {
                continue;
            }
            let Err(e) = infer.prove(self, g, start + k, false)? else {
                continue;
            };
            let speaks_of = |&&i: &&usize| {
                let is_it = &mut |n| n as usize == start + i;
                self.terms.any_param(p.subject, is_it) || self.terms.any_param(p.ty, is_it)
            };
            if let Some(&i) = given.iter().find(speaks_of) {
                return Ok(Some((i, e)));
            }
        }
        Ok(None)
    }
}
