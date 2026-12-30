//! Functions as values.
//!
//! No target can keep a function in a variable, so which one a value stands for has to be known while the program is compiled.
//! A parameter that takes a function adds a generic parameter to its own function, and the call fills it.
//! The value itself is then a constant, and calling it calls the function that the constant names.

use crate::check::{Entry, Fx};
use crate::convert::Site;
use crate::query::pass_of;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Range, Span, text};
use slag_ir::{ListId, Pass, Sym, Term, TermId};
use slag_syntax::{Ast, DeclId, Expr, ExprId, ModId, ModKind, Stmt, StmtId, Word};

impl World {
    /// The parameters of a function that take functions.
    ///
    /// They have to be found before any type can be read, because the functions are among the parameters that types refer to.
    pub(crate) fn function_params(&mut self, s: Sym, ast: &Ast) -> Res<List<DeclId>> {
        let mut out = List::new();
        let data = self.syms[s];
        if !matches!(data.kind, Kind::Func | Kind::Ctor) {
            return Ok(out);
        }
        let decl = ast.decls[data.decl];
        for &p in ast.members(decl.params) {
            let mut ty = ast.decls[p].ty;
            while let Some(Expr::ModType { base, .. }) = ty.map(|e| ast.exprs[e]) {
                ty = Some(base);
            }
            let takes_function = match ty.map(|e| ast.exprs[e]) {
                Some(Expr::FuncType { .. }) => true,
                Some(_) => match self.alias_type(s, ast, ty)? {
                    Some(t) => self.is_function(t),
                    None => false,
                },
                None => false,
            };
            if takes_function {
                out.push(p);
            }
        }
        Ok(out)
    }
    pub fn is_function(&self, t: TermId) -> bool {
        matches!(self.terms.get(t), Term::Func { .. })
    }
    /// Whether a declaration is code that takes parameters and gives a result.
    pub fn has_function_type(&self, s: Sym) -> bool {
        matches!(self.kind(s), Kind::Func | Kind::Ctor) || self.kind(s).is_accessor()
    }
    /// The type of a function that has these arguments. The value to which a method belongs is its first parameter.
    pub fn function_type(&mut self, s: Sym, args: ListId) -> Res<TermId> {
        let sig = self.sig(s)?;
        let sig = self.fill_sig(sig, args)?;
        Ok(self.type_of_sig(&sig))
    }
    fn type_of_sig(&mut self, sig: &Sig) -> TermId {
        let this = sig.this.map(|pass| (pass, sig.this_type));
        let params = sig.params.iter().map(|p| (p.pass, p.ty));
        let params: List<TermId> = this
            .into_iter()
            .chain(params)
            .map(|(pass, ty)| match pass {
                Pass::In => ty,
                pass => self.terms.add(Term::Mode { pass, ty }),
            })
            .collect();
        let params = self.terms.add_list(&params);
        self.terms.add(Term::Func {
            params,
            result: sig.result,
            throws: TermId::VOID,
        })
    }
    /// The generic parameter for the function that a parameter takes.
    pub fn function_of_param(&self, g: GenericsId, p: &Param) -> Option<u32> {
        if !self.is_function(p.ty) {
            return None;
        }
        let params = &self.generics_table[g].params;
        let found = params
            .iter()
            .position(|q| q.kind == ParamKind::Func && q.span == p.span);
        found.map(|i| i as u32)
    }
    /// The function that a parameter takes when a call gives none.
    pub(crate) fn default_callee(&mut self, s: Sym, p: &Param) -> Res<TermId> {
        let ast = self.ast_of(s);
        let Some(e) = p.decl.and_then(|d| ast.decls[d].init) else {
            return Ok(TermId::VOID);
        };
        let mut fx = Fx::for_decl(self, s)?;
        fx.quiet = true;
        let n = fx.value(e)?;
        let n = fx.convert(n, p.ty, Site::Implicit)?;
        Ok(fx.given_function(n))
    }
}

impl Fx<'_> {
    /// The function that a name means, and its type. `None` when it could be several, or when something is missing.
    pub(crate) fn function_value(&mut self, n: NodeId) -> Res<Option<(TermId, TermId)>> {
        let NodeKind::Overload(set) = self.t.nodes[n].kind else {
            return Ok(None);
        };
        let mut found = None;
        for c in List::from(self.t.cands(set)) {
            if let Some(f) = self.as_function(c)?
                && found.replace(f).is_some()
            {
                return Ok(None);
            }
        }
        Ok(found)
    }
    /// A candidate as a value. `None` when it needs more than its arguments.
    fn as_function(&mut self, c: Cand) -> Res<Option<(TermId, TermId)>> {
        if self.w.kind(c.sym) != Kind::Func {
            return Ok(None);
        }
        let g = self.w.generics(c.sym)?;
        let table = &self.w.generics_table[g];
        // Whoever calls the value would not know that it needs one more argument.
        if table.params.iter().any(|p| p.kind == ParamKind::Func) {
            return Ok(None);
        }
        let given = List::from(self.t.args(c.given));
        if given.len() < table.own as usize {
            return Ok(None);
        }
        // Another candidate may be the one that is meant, so a missing argument is no mistake yet.
        let quiet = core::mem::replace(&mut self.quiet, true);
        let args = self.args_from(c, Some(&given));
        self.quiet = quiet;
        let Some(Ok(args)) = args? else {
            return Ok(None);
        };
        let sig = self.w.sig(c.sym)?;
        let sig = self.w.fill_sig(sig, args)?;
        // A method also needs the value that it belongs to.
        if sig.this.is_some() || sig.throws != TermId::VOID || sig.variadic {
            return Ok(None);
        }
        let ty = self.w.type_of_sig(&sig);
        Ok(Some((self.member_ref(c, args)?, ty)))
    }
    /// The name of a function as a value of its type, where nothing says which type is needed.
    pub(crate) fn with_function_type(&mut self, n: NodeId) -> Res<NodeId> {
        let span = self.span(n);
        Ok(match self.function_value(n)? {
            Some((func, ty)) => self.node(NodeKind::Func(func), ty, span),
            None => n,
        })
    }
    /// Chooses the function that has a certain type.
    pub(crate) fn choose_function(
        &mut self,
        set: SetId,
        to: TermId,
        span: Span,
    ) -> Res<Option<(NodeId, u32)>> {
        if !self.w.is_function(to) {
            return Ok(None);
        }
        for c in List::from(self.t.cands(set)) {
            if let Some((func, ty)) = self.as_function(c)?
                && self.w.equal(self.cx, ty, to)?
            {
                return Ok(Some((self.node(NodeKind::Func(func), to, span), 0)));
            }
        }
        Ok(None)
    }
    /// Reports words that say how a function type takes an argument. A value that is called takes all of them by value.
    pub(crate) fn check_passing(&mut self, mods: Range<ModId>) {
        for m in List::from(self.ast.mods.slice(mods)) {
            let ModKind::Word(w) = m.kind else {
                continue;
            };
            if w != Word::In && pass_of(&[m]) == Pass::In {
                continue;
            }
            let help = match w {
                Word::In => "remove it, because the function gets every argument like this",
                _ => "let the function return the new value",
            };
            let what = text!("'{}' is not allowed in a function type", w.text());
            self.report(Diag::error(31201, m.span, what).help(help));
        }
    }
    /// The function that is given to a parameter. The expansion reports a value that could be any function.
    pub(crate) fn given_function(&self, n: NodeId) -> TermId {
        match self.t.nodes[n].kind {
            NodeKind::Func(f) => f,
            _ => TermId::VOID,
        }
    }

    /// Calls a value whose type is that of a function.
    pub(crate) fn invoke(&mut self, f: NodeId, given: &[NodeId], span: Span) -> Res<NodeId> {
        let Node {
            kind, ty, span: at, ..
        } = self.t.nodes[f];
        let Term::Func { params, result, .. } = self.w.terms.get(ty) else {
            return Ok(self.error_node(span));
        };
        let token = self.token_of(span);
        // Like upstream, only the function that has the parameter can call it.
        let func = match kind {
            NodeKind::Func(f) if !matches!(self.w.terms.get(f), Term::Ref { .. }) => f,
            // The parameter has a function, but its type did not show that when the parameters of its function were read.
            NodeKind::Local(l) if self.t.locals[l].pass.is_some() => {
                let what = "a call of a parameter whose function is not known here";
                self.report(
                    Diag::unsupported(at, what, "call it in the function that has the parameter")
                        .token(token),
                );
                return Ok(self.error_node(span));
            }
            _ => {
                let what = self.describe(f);
                self.report(
                    Diag::error(33070, at, text!("{what} cannot be called"))
                        .token(token)
                        .help("give it to a function with a parameter of this type, which can call it"),
                );
                return Ok(self.error_node(span));
            }
        };
        let params = List::from(self.w.terms.list(params));
        if given.len() != params.len() {
            let (is, wanted) = (given.len(), params.len());
            let plural = if wanted == 1 { "" } else { "s" };
            let what = text!("this function takes {wanted} argument{plural}, but {is} are given");
            self.report(Diag::error(39999, at, what).token(token));
            return Ok(self.error_node(span));
        }
        let mut args = List::new();
        for (&n, &p) in given.iter().zip(&params) {
            args.push(self.convert(n, p, Site::Argument)?);
        }
        if args.iter().any(|&n| self.is_error(n)) {
            return Ok(self.error_node(span));
        }
        let args = self.refs(&args);
        Ok(self.node(NodeKind::Call { func, args }, result, span))
    }

    // Variables.

    /// Changes which function a variable stands for, if this statement of a block does that. `names` is where the names of the block begin.
    ///
    /// Only such a statement runs exactly once between the declaration and everything that follows in the block.
    pub(crate) fn changes_function(&mut self, s: StmtId, names: usize) -> Res<bool> {
        let Stmt::Expr(e) = self.ast.stmts[s] else {
            return Ok(false);
        };
        let Expr::Assign {
            op: None,
            left,
            right,
        } = self.ast.exprs[e]
        else {
            return Ok(false);
        };
        let Some((at, l)) = self.function_variable(left) else {
            return Ok(false);
        };
        if at < names || self.t.locals[l].place != Place::Var {
            return Ok(false);
        }
        let n = self.value(right)?;
        let n = self.convert(n, self.t.locals[l].ty, Site::Implicit)?;
        if !self.is_error(n) {
            self.t.locals[l].value = Some(self.given_function(n));
        }
        Ok(true)
    }
    /// The variable of a function type that an expression names, with its place among the names.
    fn function_variable(&self, e: ExprId) -> Option<(usize, LocalId)> {
        let Expr::Name(name) = self.ast.exprs[e] else {
            return None;
        };
        let at = self.names.iter().rposition(|&(n, _)| n == name)?;
        // What a lambda has taken from the code around cannot be changed, which is reported like for any other variable.
        if self.lambdas.last().is_some_and(|a| a.starts_after(at)) {
            return None;
        }
        match self.names[at].1 {
            Entry::Local(l) if self.w.is_function(self.t.locals[l].ty) => Some((at, l)),
            _ => None,
        }
    }
    /// Reports an assignment after which nobody knows which function a variable stands for.
    pub(crate) fn assigns_function(&mut self, left: ExprId, span: Span) -> bool {
        let Some((_, l)) = self.function_variable(left) else {
            return false;
        };
        let name = text!("{}", self.w.name(self.t.locals[l].name));
        let token = self.token_of(span);
        self.report(
            Diag::error(
                55216,
                span,
                text!(
                    "which function '{name}' stands for would only be known at run time after this"
                ),
            )
            .token(token)
            .help("give each function to the call that uses it"),
        );
        true
    }
}
