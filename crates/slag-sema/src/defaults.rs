//! What generic parameters are when nobody writes them, and the order in which they may speak of each other.

use crate::check::Fx;
use crate::infer::Infer;
use crate::world::*;
use slag_base::{Code, Diag, List, Name, Severity, text};
use slag_ir::{Pass, Sym};
use slag_syntax::{Ast, Decl, DeclId, DeclKind, Expr, ExprId, Special};

/// What a generic parameter says about itself.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Says {
    Constraint,
    Default,
}

/// The names that have to be known before an expression is. The size of a type is found last, so it may be that of a parameter that comes later.
fn names_needed(ast: &Ast, e: ExprId) -> List<Name> {
    let (mut todo, mut names) = (List::from([e]), List::new());
    while let Some(e) = todo.pop() {
        match ast.exprs[e] {
            Expr::Name(name) => names.push(name),
            Expr::Special {
                what: Special::SizeOf | Special::AlignOf,
                ..
            } => {}
            _ => todo.extend(ast.parts(e)),
        }
    }
    names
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
    /// Reports defaults of the parameters of a function that no call could ever use.
    pub(crate) fn check_param_defaults(&mut self, ast: &Ast, d: DeclId) {
        let mut before = None;
        for &p in ast.members(ast.decls[d].params) {
            let decl = &ast.decls[p];
            let name = text!("{}", self.name(decl.name));
            match (decl.init, &before) {
                (Some(e), _) => {
                    before = Some((name.clone(), ast.expr_spans[e]));
                    let pass = crate::query::pass_of(ast.mods(p));
                    if matches!(pass, Pass::Out | Pass::InOut) {
                        let word = pass.text().trim_end();
                        let what = text!("the '{word}' parameter '{name}' cannot have a default");
                        let d =
                            Diag::error(30700, ast.expr_spans[e], what).token(ast.expr_tokens[e]);
                        self.diags.push(d.help("remove it, because the function needs a variable to put its result into"));
                    }
                }
                (None, Some((earlier, at))) => {
                    let what = text!(
                        "the parameter '{name}' needs a default, because '{earlier}' before it has one"
                    );
                    let d = Diag::error(30704, decl.name_span, what);
                    let d = d.label(
                        *at,
                        text!("a call can leave out '{earlier}' only together with all after it"),
                    );
                    let help = text!("give '{name}' a default too, or write it before '{earlier}'");
                    self.diags.push(d.help(help));
                    // The others behind it are the same mistake.
                    return;
                }
                (None, None) => {}
            }
        }
    }
    /// Warns about defaults that break a constraint. Without that a mistake would only come up where somebody relies on them.
    ///
    /// It is no error, because like upstream everybody who names the argument can use the declaration.
    /// Whoever does not gets an error with the same number and place, which takes the place of the warning.
    pub(crate) fn check_defaults(&mut self, s: Sym) -> Res<()> {
        if let Some(d) = self.unfit_default(s, Severity::Warning)? {
            self.diags.push(
                d.help("write one that does, or remove it so that everybody names the argument"),
            );
        }
        Ok(())
    }
    /// What is wrong with the first default of a declaration that breaks a constraint.
    pub(crate) fn unfit_default(&mut self, s: Sym, severity: Severity) -> Res<Option<Diag>> {
        let ast = self.ast_of(s);
        let params = ast.members(ast.decls[self.syms[s].decl].generics);
        // A declaration without parameters of its own sees those around it, which are checked where they stand.
        if params.iter().all(|&p| ast.decls[p].init.is_none()) {
            return Ok(None);
        }
        let Some((i, e)) = self.wrong_default(s)? else {
            return Ok(None);
        };
        let p = params[i];
        let Some(init) = ast.decls[p].init else {
            return Ok(None);
        };
        let g = self.generics(s)?;
        let name = text!("{}", self.name(ast.decls[p].name));
        let mut fx = Fx::for_decl(self, s)?;
        let why = fx.explain(g, e);
        let span = fx.token_of(ast.expr_spans[init]);
        let message =
            text!("the default of the generic parameter '{name}' does not fulfil its constraint");
        Ok(Some(
            Diag::new(severity, Code::upstream(38029), span, message).here(why),
        ))
    }
    /// The first generic parameter whose default breaks a constraint whatever the others are, and what is wrong with it.
    fn wrong_default(&mut self, s: Sym) -> Res<Option<(usize, crate::infer::Unsolved)>> {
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
