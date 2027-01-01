//! Functions that a program gives in place of what would be made from another function.
//!
//! Either the function names them, as in `[ForwardDerivative(g)]`, or they name the function, as in `[ForwardDerivativeOf(f)]` and `__func_extension fwd_diff(f)(...)`.
//! In both cases overload resolution finds the other side: the call that is tried has the parameters that the derivative must have.

use crate::access::Access;
use crate::call::Misfit;
use crate::check::Fx;
use crate::diff::{Derived, Role};
use crate::infer::{Infer, Unsolved};
use crate::meaning::Wanted;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Name, Set, Span, Text, list, text};
use slag_ir::{ListId, Pass, Sym, Term, TermId};
use slag_syntax::{Ast, DeclId, DeclKind, Expr, ExprId, Special};

/// What a program can give for a function.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Custom {
    /// Used as `fwd_diff(f)`.
    Forward,
    /// Used as `bwd_diff(f)`.
    Backward,
    /// `__apply(f)`: gives the result and a value that knows the way back.
    Apply,
    /// Takes the place of the function in all derivatives.
    Primal,
}

impl Custom {
    pub(crate) const ALL: [Custom; 4] = [
        Custom::Forward,
        Custom::Backward,
        Custom::Apply,
        Custom::Primal,
    ];
    /// The attribute with which a function names the other one.
    fn attribute(self, names: &AttrNames) -> Name {
        match self {
            Custom::Forward => names.forward_derivative,
            Custom::Backward => names.backward_derivative,
            Custom::Apply => Name::NONE,
            Custom::Primal => names.primal_substitute,
        }
    }
    /// The attribute with which a function says what it belongs to.
    fn attribute_of(self, names: &AttrNames) -> Name {
        match self {
            Custom::Forward => names.forward_derivative_of,
            Custom::Backward => names.backward_derivative_of,
            Custom::Apply => Name::NONE,
            Custom::Primal => names.primal_substitute_of,
        }
    }
    fn derived(self) -> Option<Derived> {
        match self {
            Custom::Forward => Some(Derived::Forward),
            Custom::Backward => Some(Derived::Backward),
            _ => None,
        }
    }
}

/// A function that says what it belongs to.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Offer {
    kind: Custom,
    by: Sym,
    target: ExprId,
}

/// The last name in an expression that names a function.
fn last_name(ast: &Ast, mut e: ExprId) -> Name {
    loop {
        e = match ast.exprs[e] {
            Expr::Name(n) | Expr::Member { name: n, .. } => return n,
            Expr::Generic { base, .. } => base,
            Expr::Paren(e) => e,
            _ => return Name::NONE,
        }
    }
}
/// The operator and the function in `__func_extension fwd_diff(f)(...)`.
fn extension_target(ast: &Ast, d: DeclId) -> Option<(Custom, ExprId)> {
    let decl = &ast.decls[d];
    let Some(Expr::Special { what, args }) = decl.init.map(|e| ast.exprs[e]) else {
        return None;
    };
    let kind = match what {
        Special::FwdDiff => Custom::Forward,
        Special::BwdDiff => Custom::Backward,
        Special::ApplyForBwd => Custom::Apply,
        _ => return None,
    };
    let &f = ast.args(args).first()?;
    Some((kind, f))
}

impl World {
    /// Notes what a new declaration says about other functions.
    pub(crate) fn note_offers(&mut self, ast: &Ast, d: DeclId, by: Sym) {
        let mut add = |kind, target| {
            let name = last_name(ast, target);
            self.offers
                .get_or_insert_with(name, List::new)
                .push(Offer { kind, by, target });
        };
        if ast.decls[d].kind == DeclKind::FuncExtension {
            if let Some((kind, f)) = extension_target(ast, d) {
                add(kind, f);
            }
            return;
        }
        for m in ast.mods(d) {
            for kind in Custom::ALL {
                if m.name == kind.attribute_of(&self.attrs)
                    && !m.name.is_none()
                    && let Some(&e) = ast.args(m.args).first()
                {
                    add(kind, e);
                }
            }
        }
    }
    /// The modules of the program that say something about functions of others.
    ///
    /// Every module that comes after them sees that, also those that do not import them.
    pub fn offering(&self) -> Set<ModuleId> {
        let all = self.offers.values().flatten();
        let by = all.filter(|o| !self.has(o.by, flag::LIBRARY));
        by.map(|o| self.module_of(o.by)).collect()
    }
    /// What has been said about a function by others.
    fn offers_for(&self, f: Sym) -> List<Offer> {
        let name = match self.kind(f) {
            Kind::Get => self.attrs.get,
            Kind::Set => self.attrs.set,
            Kind::RefGet => self.attrs.ref_,
            _ => self.syms[f].name,
        };
        let all = self.offers.get(&name).into_iter().flatten().copied();
        all.filter(|o| self.checking.is_none_or(|m| self.module_of(o.by) <= m))
            .collect()
    }
    /// Finds everything that a function says about others or names for itself, so that mistakes in it are reported.
    pub(crate) fn check_customs(&mut self, f: Sym) -> Res<()> {
        for kind in Custom::ALL {
            self.named_custom(kind, f)?;
        }
        let ast = self.ast_of(f);
        let d = self.syms[f].decl;
        let mut targets = List::new();
        if self.is_extension(f) {
            if !self.check_function_extension(f, &ast, d)? {
                return Ok(());
            }
            targets.extend(extension_target(&ast, d));
        }
        for kind in Custom::ALL {
            let name = kind.attribute_of(&self.attrs);
            if let Some(m) = ast.attr(d, name)
                && let Some(&e) = ast.args(m.args).first()
            {
                targets.push((kind, e));
            }
        }
        for (kind, target) in targets {
            self.offer_target(Offer {
                kind,
                by: f,
                target,
            })?;
        }
        Ok(())
    }
    /// Whether the program tries to give a derivative to a function with this name, and only that derivative has been reported as wrong.
    pub(crate) fn is_given_wrongly(&mut self, how: Derived, f: Sym) -> Res<bool> {
        if !self.reference_params(f)?.is_empty() {
            // No other derivative would help, so its uses are mistakes, too.
            return Ok(false);
        }
        for o in self.offers_of(how, f) {
            if self.offer_target(o)?.is_error() {
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// The derivatives of one kind that others give to a function with this name.
    pub(crate) fn offers_of(&self, how: Derived, f: Sym) -> List<Offer> {
        let mut all = self.offers_for(f);
        all.retain(|o| match how {
            Derived::Forward => o.kind == Custom::Forward,
            _ => matches!(o.kind, Custom::Backward | Custom::Apply),
        });
        all
    }
    /// Whether a `__func_extension` has a meaning in this file.
    ///
    /// One without a meaning is not declared as a function, so nothing looks at its parameters and its body, and mistakes there do not stop the program.
    pub(crate) fn allows_extensions(&self, unit: UnitId) -> bool {
        let options = &self.units[unit].options;
        options.library || options.experimental
    }
    pub(crate) fn tell_ignored(&mut self, ast: &Ast, d: DeclId) {
        let decl = &ast.decls[d];
        let at = decl.init.map_or(decl.span, |e| ast.expr_tokens[e]);
        let what = "'__func_extension' is experimental, so this one is ignored";
        self.diags
            .push(Diag::warning(30131, at, what).help("compile with '-experimental-feature'"));
    }
    /// Checks what a `__func_extension` says before the function is looked for. `false` when that makes no sense.
    fn check_function_extension(&mut self, by: Sym, ast: &Ast, d: DeclId) -> Res<bool> {
        let Some(e) = ast.decls[d].init else {
            return Ok(false);
        };
        let at = ast.expr_tokens[e];
        let help = "name the derivative as 'fwd_diff(f)', 'bwd_diff(f)' or '__apply(f)'";
        let number = match ast.exprs[e] {
            Expr::Special { what, .. } => match what {
                Special::FwdDiff | Special::BwdDiff => return Ok(true),
                Special::ApplyForBwd => {
                    let sig = self.sig(by)?;
                    let result = self.sig_table[sig].result;
                    if self.tuple_items(result).len() == 2 || self.terms.has_error(result) {
                        return Ok(true);
                    }
                    self.diags.push(
                        Diag::error(
                            30127,
                            at,
                            "an extension of '__apply' has to return two values",
                        )
                        .help("return a 'Tuple' of the result and a value that computes the derivatives from it"),
                    );
                    return Ok(false);
                }
                Special::DispatchKernel => 30129,
                _ => 30126,
            },
            _ => 30126,
        };
        self.diags
            .push(Diag::error(number, at, "this is no derivative of a function").help(help));
        Ok(false)
    }
    /// A public function cannot rely on a derivative in a module that its users do not see.
    fn check_reach(&mut self, f: Sym, by: Sym, at: Span) {
        let (own, other) = (self.module_of(f), self.module_of(by));
        if own == other || self.modules[other].library || self.access_of(f) != Access::Public {
            return;
        }
        let mut seen = list![own];
        let mut next = 0;
        while let Some(&m) = seen.get(next) {
            next += 1;
            for &e in &self.modules[m].exports {
                if e == other {
                    return;
                }
                if !seen.contains(&e) {
                    seen.push(e);
                }
            }
        }
        let name = text!("{}", self.sym_name(by));
        self.diags.push(
            Diag::error(
                31162,
                at,
                text!("the users of this public function cannot see its derivative '{name}'"),
            )
            .help("write '__exported import' for the module of the derivative"),
        );
    }
    /// The function that an attribute of `f` names, with the parameters of `f`.
    pub(crate) fn named_custom(&mut self, kind: Custom, f: Sym) -> Res<Option<TermId>> {
        let ast = self.ast_of(f);
        let name = kind.attribute(&self.attrs);
        if name.is_none() || self.is_made(f) {
            return Ok(None);
        }
        let Some(m) = ast.attr(self.syms[f].decl, name) else {
            return Ok(None);
        };
        let Some(&e) = ast.args(m.args).first() else {
            return Ok(None);
        };
        let at = self.mark_span(m);
        let t = self.custom_fact((kind, f, e), |fx| fx.find_derivative(kind, f, e, at))?;
        Ok(Some(t))
    }
    /// The function that another one belongs to, with the parameters of that other one.
    fn offer_target(&mut self, o: Offer) -> Res<TermId> {
        let ast = self.ast_of(o.by);
        let name = o.kind.attribute_of(&self.attrs);
        let d = self.syms[o.by].decl;
        let at = match ast.attr(d, name) {
            Some(m) => self.mark_span(m),
            None => ast.decls[d]
                .init
                .map_or(ast.expr_spans[o.target], |e| ast.expr_tokens[e]),
        };
        self.custom_fact((o.kind, o.by, o.target), |fx| fx.find_original(o, at))
    }
    /// Whether a derivative of this kind belongs to the same value as the function.
    fn keeps_this(&mut self, kind: Custom, f: Sym) -> Res<bool> {
        let sig = self.sig(f)?;
        let sig = &self.sig_table[sig];
        if sig.this.is_none() {
            return Ok(false);
        }
        let (ty, no_diff) = (sig.this_type, sig.no_diff_this);
        let cx = self.generics(f)?;
        Ok(kind_keeps_this(kind) || self.role(cx, ty, no_diff)? == Role::Plain)
    }
    fn custom_fact(
        &mut self,
        key: (Custom, Sym, ExprId),
        find: impl FnOnce(&mut Fx<'_>) -> Res<TermId>,
    ) -> Res<TermId> {
        match self.customs.get(&key) {
            Some(&Fact::Done(t)) => return Ok(t),
            Some(Fact::Busy) => return Ok(TermId::ERROR),
            _ => {}
        }
        self.customs.insert(key, Fact::Busy);
        let r = self.fact(|w| find(&mut Fx::for_decl(w, key.1)?));
        self.customs.insert(key, r.map_or(Fact::Open, Fact::Done));
        r
    }

    /// Whether the program gives a derivative of a function, and whether everything about the function promises to look only at the arguments.
    pub fn sources_of_derivative(&mut self, f: Sym) -> Res<(bool, bool)> {
        let mut is_pure = self.has_attr(f, self.attrs.read_none);
        let mut is_given = false;
        for kind in [Custom::Forward, Custom::Backward, Custom::Apply] {
            if let Some(by) = self.any_custom(kind, f)? {
                is_given = true;
                is_pure &= self.has_attr(by, self.attrs.read_none);
            }
        }
        Ok((is_given, is_pure))
    }

    /// Whether the program gives something of this kind for a function, at least for some generic arguments.
    pub(crate) fn has_custom(&mut self, kind: Custom, f: Sym) -> Res<bool> {
        Ok(self.any_custom(kind, f)?.is_some())
    }
    /// The function that the program gives for some generic arguments of `f`. `f` itself when that has been found to be wrong.
    pub(crate) fn any_custom(&mut self, kind: Custom, f: Sym) -> Res<Option<Sym>> {
        for f in self.declarations_of(f)? {
            if let Some(by) = self.any_custom_of(kind, f)? {
                return Ok(Some(by));
            }
        }
        Ok(None)
    }
    /// The same for a single declaration, whatever other modules say about the function.
    pub(crate) fn any_custom_of(&mut self, kind: Custom, f: Sym) -> Res<Option<Sym>> {
        if let Some(t) = self.named_custom(kind, f)? {
            return Ok(Some(t.head(self).unwrap_or(f)));
        }
        for o in self.offers_for(f) {
            if o.kind == kind && self.offer_target(o)?.head(self) == Some(f) {
                return Ok(Some(o.by));
            }
        }
        Ok(None)
    }
    /// What the program gives for a function with these arguments. An error term when it is wrong, which has been reported.
    pub fn custom(&mut self, kind: Custom, func: TermId) -> Res<Option<TermId>> {
        let Term::Ref { sym, args } = self.terms.get(func) else {
            return Ok(None);
        };
        for f in self.declarations_of(sym)? {
            if let Some(t) = self.custom_of(kind, f, args)? {
                return Ok(Some(t));
            }
        }
        Ok(None)
    }
    fn custom_of(&mut self, kind: Custom, sym: Sym, args: ListId) -> Res<Option<TermId>> {
        if let Some(t) = self.named_custom(kind, sym)? {
            return self.fill(t, args).map(Some);
        }
        for o in self.offers_for(sym) {
            if o.kind != kind {
                continue;
            }
            let target = self.offer_target(o)?;
            let Term::Ref {
                sym: s,
                args: known,
            } = self.terms.get(target)
            else {
                continue;
            };
            if s != sym {
                continue;
            }
            if let Some(args) = self.match_args(o.by, sym, known, args)? {
                return Ok(Some(self.terms.add(Term::Ref { sym: o.by, args })));
            }
        }
        Ok(None)
    }
    /// The function that a `__func_extension` belongs to, with the parameters of the extension.
    pub(crate) fn extension_of(&mut self, by: Sym) -> Res<TermId> {
        let ast = self.ast_of(by);
        match extension_target(&ast, self.syms[by].decl) {
            Some((kind, target)) => self.offer_target(Offer { kind, by, target }),
            None => Ok(TermId::ERROR),
        }
    }
    fn is_extension(&self, by: Sym) -> bool {
        !self.is_made(by)
            && self.ast_of(by).decls[self.syms[by].decl].kind == DeclKind::FuncExtension
    }
    /// Whether a `__func_extension` says something about a function with these arguments.
    pub(crate) fn is_extended(&mut self, func: TermId) -> Res<bool> {
        let Term::Ref { sym, args } = self.terms.get(func) else {
            return Ok(false);
        };
        for o in self.offers_for(sym) {
            if self.is_extension(o.by) && self.extension_args(o, sym, args)?.is_some() {
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// The arguments for the extension `o.by` with which it belongs to `f` with `args`.
    fn extension_args(&mut self, o: Offer, f: Sym, args: ListId) -> Res<Option<ListId>> {
        let target = self.offer_target(o)?;
        match self.terms.get(target) {
            Term::Ref { sym, args: known } if sym == f => self.match_args(o.by, f, known, args),
            _ => Ok(None),
        }
    }
    /// The arguments for `by` with which its idea of the arguments of `f` becomes the real ones.
    fn match_args(&mut self, by: Sym, f: Sym, known: ListId, args: ListId) -> Res<Option<ListId>> {
        let found = self.find_args(GenericsId(0), by, f, known, args)?;
        Ok(found.and_then(|r| r.ok()))
    }
    /// The same for arguments with the parameters of `cx`. An error says that they are others, or do not say everything.
    fn find_args(
        &mut self,
        cx: GenericsId,
        by: Sym,
        f: Sym,
        known: ListId,
        args: ListId,
    ) -> Res<Option<Result<ListId, Unsolved>>> {
        let g = self.generics(by)?;
        let of = self.generics(f)?;
        let mut infer = Infer::new(self, g);
        infer.exact = true;
        // As in a call, a pack that nothing speaks of is empty.
        infer.in_call = true;
        let (known, args) = (
            List::from(self.terms.list(known)),
            List::from(self.terms.list(args)),
        );
        let mut pairs = List::new();
        for (i, (&k, &a)) in known.iter().zip(&args).enumerate() {
            // The same type can have several proofs, and which one it is does not matter.
            if self.generics_table[of].params[i].kind.is_proof() {
                continue;
            }
            if !infer.unify(self, cx, k, a)? {
                return Ok(None);
            }
            pairs.push((k, a));
        }
        Ok(match infer.solve(self, cx)? {
            Ok(solved) => {
                let is_same = self.keeps_values(cx, g, &pairs, solved.args)?;
                is_same.then_some(Ok(solved.args))
            }
            Err(e) => Some(Err(e)),
        })
    }
    /// How `__func_extension __apply(f)` receives `this`, which it does not declare.
    pub(crate) fn this_of_extension(&mut self, by: Sym) -> Res<Option<(Pass, TermId)>> {
        let ast = self.ast_of(by);
        let Some((Custom::Apply, f)) = extension_target(&ast, self.syms[by].decl) else {
            return Ok(None);
        };
        let mut fx = Fx::for_decl(self, by)?;
        fx.quiet = true;
        let n = fx.function_name(f)?;
        let NodeKind::Overload(set) = fx.t.nodes[n].kind else {
            return Ok(None);
        };
        for c in List::from(fx.t.cands(set)) {
            let sig = self.sig(c.sym)?;
            let (this, ty) = (self.sig_table[sig].this, self.sig_table[sig].this_type);
            if let Some(pass) = this {
                return Ok(Some((pass, self.fill(ty, c.outer)?)));
            }
        }
        Ok(None)
    }
}

pub(crate) trait Head {
    fn head(self, w: &World) -> Option<Sym>;
}
impl Head for TermId {
    /// The declaration that a term for a function means.
    fn head(self, w: &World) -> Option<Sym> {
        match w.terms.get(self) {
            Term::Ref { sym, .. } => Some(sym),
            Term::Proj { req, .. } => Some(req),
            _ => None,
        }
    }
}

impl Fx<'_> {
    /// Adds the derivatives that a `__func_extension` gives for a function. False when there are none.
    pub(crate) fn given_candidates(
        &mut self,
        how: Derived,
        c: Cand,
        out: &mut List<Cand>,
    ) -> Res<bool> {
        let kinds: &[Custom] = match how {
            Derived::Forward => &[Custom::Forward],
            Derived::Backward => &[Custom::Backward, Custom::Apply],
            _ => &[],
        };
        let mut offers = List::new();
        for &kind in kinds {
            for o in self.w.offers_for(c.sym) {
                if o.kind == kind && self.w.is_extension(o.by) {
                    offers.push(o);
                }
            }
        }
        if offers.is_empty() {
            return Ok(false);
        }
        let written = self.written_args(c)?;
        for o in offers {
            let mut outer = ListId::EMPTY;
            match written {
                Some(args) => match self.w.extension_args(o, c.sym, args)? {
                    Some(args) => outer = args,
                    None => continue,
                },
                // The arguments of the call say what the extension is used for.
                None => {
                    if self.w.offer_target(o)?.head(self.w) != Some(c.sym) {
                        continue;
                    }
                }
            }
            out.push(Cand {
                sym: self.w.given(how, o.by)?,
                outer,
                proof: None,
                given: slag_base::Range::EMPTY,
                ..c
            });
            if written.is_some() {
                return Ok(true);
            }
        }
        // Without arguments the function may also be meant for others than those of the extensions.
        Ok(false)
    }
    /// The arguments of a function that is named without a call, if the program wrote all of them.
    fn written_args(&mut self, c: Cand) -> Res<Option<ListId>> {
        let given = List::from(self.t.args(c.given));
        let quiet = core::mem::replace(&mut self.quiet, true);
        let r = self.args_from(c, Some(&given));
        self.quiet = quiet;
        Ok(r?.and_then(|r| r.ok()))
    }
    /// The functions that an expression names. Also `Type::property::get` and `Type::__subscript::set`, which name no value.
    pub(crate) fn function_name(&mut self, e: ExprId) -> Res<NodeId> {
        let mut at = e;
        while let Expr::Paren(e) = self.ast.exprs[at] {
            at = e;
        }
        let names = self.w.attrs;
        if let Expr::Member { base, name, .. } = self.ast.exprs[at]
            && let Expr::Member { name: member, .. } = self.ast.exprs[base]
            && self.w.name(member) == "operator[]"
            && ![names.get, names.set, names.ref_].contains(&name)
        {
            let name = text!("{}", self.w.name(name));
            let at = self.ast.expr_tokens[at];
            self.error(30027, at, text!("a subscript has no accessor '{name}'"));
            return Ok(self.error_node(at));
        }
        // An attribute stands outside of the function, where `this` only says in which type to look.
        if let Expr::Member { base, name, .. } = self.ast.exprs[at]
            && self.ast.exprs[base] == Expr::This
            && self.this.is_none()
        {
            let n = self.name(name, self.ast.expr_spans[e])?;
            return self.narrow(n, Wanted::Called);
        }
        if let Expr::Member { base, name, .. } = self.ast.exprs[at]
            && let Expr::Member {
                base: ty,
                name: member,
                ..
            } = self.ast.exprs[base]
        {
            let kind = [
                (names.get, Kind::Get),
                (names.set, Kind::Set),
                (names.ref_, Kind::RefGet),
            ];
            let kind = kind.iter().find(|(n, _)| *n == name).map(|&(_, k)| k);
            if let Some(kind) = kind
                && let Some(cands) = self.accessors(ty, member, kind)?
            {
                let range = self.t.cands.extend(cands);
                let set = self.t.sets.push(range);
                let span = self.ast.expr_spans[e];
                return Ok(self.node(NodeKind::Overload(set), TermId::OVERLOAD, span));
            }
        }
        self.expr_as(e, Wanted::Called)
    }
    fn accessors(&mut self, ty: ExprId, member: Name, kind: Kind) -> Res<Option<List<Cand>>> {
        let t = self.expr_as(ty, Wanted::Type)?;
        if !matches!(
            self.t.nodes[t].kind,
            NodeKind::Type(_) | NodeKind::Overload(_)
        ) {
            return Ok(None);
        }
        let t = self.as_type(t)?;
        if t.is_error() {
            return Ok(None);
        }
        let member = if self.w.name(member) == "operator[]" {
            self.w.attrs.subscript
        } else {
            member
        };
        let mut out = List::new();
        for c in self.members(t, None, member)? {
            if let Some(sym) = self.w.accessor(c.sym, kind) {
                out.push(Cand { sym, ..c });
            }
        }
        Ok((!out.is_empty()).then_some(out))
    }

    /// A value of the type of each parameter, for a call that is only tried.
    pub(crate) fn samples(&mut self, params: &[Param], span: Span) -> List<NodeId> {
        params
            .iter()
            .map(|p| {
                let place = if p.pass == Pass::ConstRef {
                    Place::Fixed
                } else {
                    Place::Var
                };
                let function = self.w.function_of_param(self.cx, p);
                let function = function.map(|i| self.w.terms.param(i));
                let l = self.declare_local(Name::NONE, p.ty, p.span, place, function);
                self.local_node(l, span)
            })
            .collect()
    }
    /// Finds `g` in `[ForwardDerivative(g)]`.
    fn find_derivative(&mut self, kind: Custom, f: Sym, e: ExprId, at: Span) -> Res<TermId> {
        if self.is_requirement(f) {
            self.report_requirement(31152, at);
            return Ok(TermId::ERROR);
        }
        let span = self.ast.expr_spans[e];
        let n = self.function_name(e)?;
        let NodeKind::Overload(set) = self.t.nodes[n].kind else {
            self.report(
                Diag::error(31148, at, "the function for this derivative was not found")
                    .help("name a function in this attribute"),
            );
            return Ok(TermId::ERROR);
        };
        let wanted = match kind.derived() {
            Some(how) => {
                let cx = self.w.generics(f)?;
                self.w.derived_sig(how, f, cx, None)?
            }
            None => self.w.plain_sig(f)?,
        };
        let mut params = wanted.params.clone();
        // The parameters of the types around the function belong to the type, not to the name.
        let is_plain = matches!(self.ast.exprs[e], Expr::Name(_) | Expr::Member { .. })
            && self.has_own_params(f)?;
        let own = {
            let g = &self.w.generics_table[self.cx];
            g.outer..g.outer + g.own
        };
        let mut given = List::new();
        if is_plain {
            for i in own {
                given.push(self.param_node(i, span));
            }
        }
        let given = self.refs(&given);
        // `this` has to be the same value for both, so it is no argument.
        let this = match self.w.keeps_this(kind, f)? && !params.is_empty() {
            true => self.samples(&[params.remove(0)], span).first().copied(),
            false => None,
        };
        let mut cands = List::new();
        for c in List::from(self.t.cands(set)) {
            if matches!(self.w.kind(c.sym), Kind::Func) {
                cands.push(Cand {
                    this,
                    given: if c.given.is_empty() { given } else { c.given },
                    ..c
                });
            }
        }
        if let [c] = cands[..] {
            if self.is_requirement(c.sym) {
                self.report_requirement(31153, at);
                return Ok(TermId::ERROR);
            }
            if !self.check_this(kind, f, c.sym, at)? {
                return Ok(TermId::ERROR);
            }
        }
        // What is wrong with the parameters of the function itself has a message of its own.
        if !self.w.reference_params(f)?.is_empty() {
            return Ok(TermId::ERROR);
        }
        let args = self.samples(&params, span);
        let t = match self.find_callee(&cands, &args, span)? {
            Ok(t) => t,
            Err(m) => {
                let by = cands.first().map(|c| c.sym);
                self.report_misfit(m, &args, by, at)?;
                return Ok(TermId::ERROR);
            }
        };
        let (by, by_args) = match self.w.terms.get(t) {
            Term::Ref { sym, args } => (sym, args),
            _ => {
                self.report_requirement(31153, at);
                return Ok(TermId::ERROR);
            }
        };
        if self.is_requirement(by) {
            self.report_requirement(31153, at);
            return Ok(TermId::ERROR);
        }
        let have = self.w.plain_sig_at(by, by_args)?;
        let ast = self.w.ast_of(by);
        if have.throws != TermId::VOID
            && self.w.derivative_mark(&ast, self.w.syms[by].decl).is_none()
        {
            self.w.report_throwing(by);
            return Ok(TermId::ERROR);
        }
        let skip = this.is_some() as usize;
        if this.is_none() && self.w.this_pass(f) == self.w.this_pass(by) {
            self.pass_this_alike(&mut params, &have.params);
        }
        self.check_params(&params, &have.params[skip.min(have.params.len())..], at)?;
        self.check_result(kind, self.w.syms[by].span, wanted.result, have.result)?;
        self.check_level(kind, f, by, at);
        self.check_roles(kind, f, by)?;
        self.w.check_reach(f, by, at);
        Ok(t)
    }
    /// Finds `f` in `[ForwardDerivativeOf(f)]` and `__func_extension fwd_diff(f)(...)`.
    fn find_original(&mut self, o: Offer, at: Span) -> Res<TermId> {
        let span = self.ast.expr_spans[o.target];
        let n = self.function_name(o.target)?;
        let is_extension = self.w.is_extension(o.by);
        let mut named = o.target;
        while let Expr::Generic { base, .. } = self.ast.exprs[named] {
            named = base;
        }
        let named = self.ast.expr_tokens[named];
        let NodeKind::Overload(set) = self.t.nodes[n].kind else {
            if is_extension {
                if !self.is_error(n) {
                    self.error(33070, span, "a derivative needs a function");
                }
                return Ok(TermId::ERROR);
            }
            self.report(
                Diag::error(
                    31147,
                    at,
                    "the function that this derivative belongs to was not found",
                )
                .help("name a function in this attribute"),
            );
            return Ok(TermId::ERROR);
        };
        let mut found = List::new();
        for c in List::from(self.t.cands(set)) {
            let kind = self.w.kind(c.sym);
            if matches!(kind, Kind::Func | Kind::Ctor) || kind.is_accessor() {
                found.push(c);
            }
        }
        if let [c] = found[..] {
            let number = match self.is_requirement(c.sym) {
                true => Some(31152),
                false if self.is_requirement(o.by) => Some(31153),
                false => None,
            };
            if let Some(number) = number {
                self.report_requirement(number, at);
                return Ok(TermId::ERROR);
            }
            if !self.check_references(c.sym, named)? {
                return Ok(TermId::ERROR);
            }
            if !is_extension && !self.check_this(o.kind, c.sym, o.by, at)? {
                return Ok(TermId::ERROR);
            }
        }
        let mut params = self.w.params_with_this(o.by)?;
        let sig = self.w.sig(o.by)?;
        let has_this = self.w.sig_table[sig].this.is_some();
        let mut this = None;
        if kind_keeps_this(o.kind) && has_this && !params.is_empty() {
            let first = params.remove(0);
            this = self.samples(&[first], span).first().copied();
        }
        let samples = self.samples(&params, span);
        let mut cands = List::new();
        for &c in &found {
            if is_extension
                && let Some(how) = o.kind.derived()
                && let Some(args) = self.written_args(c)?
            {
                let have = self.w.derived_sig(how, c.sym, self.cx, Some(args))?;
                let mut same = have.params.len() == params.len();
                for (a, b) in have.params.iter().zip(&params) {
                    same = same && self.w.equal(self.cx, a.ty, b.ty)?;
                }
                if same {
                    self.check_params(&have.params, &params, at)?;
                    return self.extended(o, (c.sym, args), have.result, at);
                }
            }
            let sym = match o.kind.derived() {
                Some(how) => self.w.derived(how, c.sym)?,
                None => c.sym,
            };
            cands.push(Cand { sym, this, ..c });
        }
        let t = match self.find_callee(&cands, &samples, span)? {
            Ok(t) => t,
            Err(m) if is_extension => {
                let m = match m {
                    Misfit::Count if self.has_too_many(&cands, samples.len())? => Misfit::Generics,
                    m => m,
                };
                self.report_unlike(m, &samples, at);
                return Ok(TermId::ERROR);
            }
            Err(m) => {
                self.report_misfit(m, &samples, None, at)?;
                return Ok(TermId::ERROR);
            }
        };
        let Term::Ref { sym, mut args } = self.w.terms.get(t) else {
            self.report_requirement(31152, at);
            return Ok(TermId::ERROR);
        };
        // An extension says for which arguments it is.
        if !is_extension && let Some(&c) = cands.iter().find(|c| c.sym == sym) {
            args = self.args_by_place(c, &samples)?.unwrap_or(args);
        }
        let mut wanted = self.w.plain_sig_at(sym, args)?;
        let skip = this.is_some() as usize;
        let original = self.w.origin(sym).map_or(sym, |(_, f)| f);
        if this.is_none() && self.w.this_pass(original) == self.w.this_pass(o.by) {
            self.pass_this_alike(&mut wanted.params, &params);
        }
        self.check_params(&wanted.params[skip.min(wanted.params.len())..], &params, at)?;
        if is_extension {
            return self.extended(o, (original, args), wanted.result, at);
        }
        if let Some(Err(e)) = self.w.find_args(self.cx, o.by, original, args, args)? {
            self.report_unknown_param(o, (original, args), e, at)?;
            return Ok(TermId::ERROR);
        }
        let own = self.w.plain_sig(o.by)?;
        let place = self.w.syms[o.by].span;
        self.check_result(o.kind, place, wanted.result, own.result)?;
        self.check_level(o.kind, original, o.by, at);
        self.check_roles(o.kind, original, o.by)?;
        self.check_double(o.kind, original, at);
        Ok(self.w.terms.add(Term::Ref {
            sym: original,
            args,
        }))
    }
    /// The function `f` with its arguments as the target of a `__func_extension`.
    ///
    /// `wanted` is the result of the derivative that the compiler would make, for `__apply` that of the function itself.
    /// An extension that returns something else is reported, but still belongs to the function, so that nobody misses the derivative as well.
    fn extended(
        &mut self,
        o: Offer,
        (f, args): (Sym, ListId),
        wanted: TermId,
        at: Span,
    ) -> Res<TermId> {
        let target = self.w.terms.add(Term::Ref { sym: f, args });
        if !self.w.check_solved_params(o.by, target)? {
            return Ok(target);
        }
        let have = self.w.plain_sig(o.by)?.result;
        if o.kind != Custom::Apply {
            let named = self.ast.decls[self.w.syms[o.by].decl].init;
            let named = named.map_or(at, |e| self.ast.expr_spans[e]);
            let place = self.w.sources.token_after(named).unwrap_or(at);
            self.check_result(o.kind, place, wanted, have)?;
        } else if let [result, context] = self.w.tuple_items(have)[..]
            && self.check_first(f, wanted, result, context, at)?
        {
            self.check_way_back(f, args, context, at)?;
        }
        Ok(target)
    }
    /// Whether the first value that an extension of `__apply` returns is what the function returns.
    fn check_first(
        &mut self,
        f: Sym,
        wanted: TermId,
        have: TermId,
        context: TermId,
        at: Span,
    ) -> Res<bool> {
        if self.w.equal(self.cx, wanted, have)? {
            return Ok(true);
        }
        let name = text!("{}", self.w.sym_name(f));
        let (want, have, context) = (self.show(wanted), self.show(have), self.show(context));
        let what = text!(
            "the first value of this extension has the type '{have}', but '{name}' returns '{want}'"
        );
        let help = text!("return a 'Tuple<{want}, {context}>'");
        self.report(Diag::error(30127, at, what).help(help));
        Ok(false)
    }
    /// Whether the second value that an extension of `__apply` returns computes the derivatives from that of the result.
    fn check_way_back(&mut self, f: Sym, args: ListId, context: TermId, at: Span) -> Res<()> {
        if self.w.terms.has_error(context) {
            return Ok(());
        }
        let mut v = self.w.own_view(f, self.cx)?;
        v.fill(self.w, args)?;
        if let Err(d) = self.w.way_back(f, &v, context, at)? {
            self.report(d);
        }
        Ok(())
    }

    // What can be wrong with a derivative that the program gives.

    fn is_requirement(&self, f: Sym) -> bool {
        self.w.kind(self.w.syms[f].parent) == Kind::Interface
    }
    fn report_requirement(&mut self, number: u32, at: Span) {
        let d = match number {
            31152 => Diag::error(
                number,
                at,
                "a function that an interface requires cannot have a derivative of its own",
            )
            .help("give the derivative for the function of a type"),
            _ => Diag::error(
                number,
                at,
                "a function that an interface requires cannot be the derivative of another one",
            )
            .help("name a function that has a body"),
        };
        self.report(d);
    }
    /// Whether the derivative belongs to a value exactly if the function does.
    ///
    /// A `this` with a derivative is the first argument, so nothing belongs to it.
    fn check_this(&mut self, kind: Custom, f: Sym, by: Sym, at: Span) -> Res<bool> {
        let keeps = self.w.keeps_this(kind, f)?;
        let (sig, own) = (self.w.sig(f)?, self.w.sig(by)?);
        let (wanted, have) = (self.w.sig_table[sig].this, self.w.sig_table[own].this);
        let name = text!("{}", self.w.sym_name(f));
        let d = match (keeps, have) {
            (false, None) => return Ok(true),
            (true, _) if wanted == have => return Ok(true),
            (false, Some(_)) => Diag::error(
                31156,
                at,
                text!("the derivative of '{name}' cannot belong to a value"),
            )
            .help("declare the derivative as 'static'"),
            (true, _) => Diag::error(
                31154,
                at,
                text!("the derivative of '{name}' has to belong to a value of the same type, and to receive it in the same way"),
            )
            .help("declare both without 'static', and with the same '[mutating]', '[constref]' or '[__ref]'"),
        };
        self.report(d);
        Ok(false)
    }
    /// A function that receives a variable by reference cannot get a derivative from someone else either.
    fn check_references(&mut self, f: Sym, at: Span) -> Res<bool> {
        let params = self.w.reference_params(f)?;
        let can_throw = self.w.can_throw(f)?;
        if params.is_empty() && !can_throw {
            return Ok(true);
        }
        let ast = self.w.ast_of(f);
        // A mark of the function itself has the same message.
        if self.w.derivative_mark(&ast, self.w.syms[f].decl).is_some() {
            return Ok(false);
        }
        if can_throw {
            self.w.report_throwing(f);
        }
        for p in params {
            let (f, name) = (
                text!("{}", self.w.sym_name(f)),
                text!("{}", self.w.name(p.name)),
            );
            self.report(
                Diag::error(
                    38038,
                    p.span,
                    text!(
                        "'{f}' cannot be differentiated, because it receives '{name}' by reference"
                    ),
                )
                .note_code(38038, at, "a derivative is given for it here")
                .help("pass the parameter by value"),
            );
        }
        Ok(false)
    }
    /// Whether there are more arguments than generic functions take. Without generic arguments there is no function that refuses them.
    fn has_too_many(&mut self, cands: &[Cand], args: usize) -> Res<bool> {
        for c in cands {
            let (g, sig) = (self.w.generics(c.sym)?, self.w.sig(c.sym)?);
            let is_open = self.w.generics_table[g].own > 0 && c.given.is_empty();
            if !is_open || args <= self.w.sig_table[sig].params.len() {
                return Ok(false);
            }
        }
        Ok(true)
    }
    /// Says why a `__func_extension` does not have the parameters of the derivative that it names.
    fn report_unlike(&mut self, m: Misfit, args: &[NodeId], at: Span) {
        let mut have = Text::new();
        for (i, &a) in args.iter().enumerate() {
            have.push_str(if i > 0 { ", " } else { "" });
            have.push_str(&self.show(self.ty(a)));
        }
        let d = match m {
            Misfit::Argument(i, wanted) => {
                let (wanted, have) = (self.show(wanted), self.show(self.ty(args[i])));
                Diag::error(
                    30019,
                    at,
                    text!(
                        "parameter {i} of this derivative has the type '{have}', but needs the type '{wanted}'"
                    ),
                )
            }
            Misfit::Generics => Diag::error(
                33070,
                at,
                text!("no generic arguments give this derivative the parameters ({have})"),
            ),
            _ => Diag::error(
                39999,
                at,
                text!("this derivative has other parameters than ({have})"),
            ),
        };
        self.report(d.help("use the parameters of the derivative that the compiler would make"));
    }
    /// Says that nobody who uses a derivative of `f` can say what a generic parameter of the derivative is.
    ///
    /// The derivative would never be used, and the one that the compiler makes would silently take its place.
    fn report_unknown_param(
        &mut self,
        o: Offer,
        (f, args): (Sym, ListId),
        e: Unsolved,
        at: Span,
    ) -> Res<()> {
        let g = self.w.generics(o.by)?;
        let g = &self.w.generics_table[g];
        let named = self.w.terms.list(args);
        let is_named = |i| {
            let mut named = named.iter();
            named.any(|&t| self.w.terms.any_param(t, &mut |n| n == i))
        };
        // What has an argument fulfils its constraints, so it is a default that does not.
        let param = match e {
            Unsolved::Missing { param, .. } => Some(param),
            _ => (g.outer..g.outer + g.own).find(|&i| !is_named(i)),
        };
        let Some(param) = param.map(|i| g.params[i as usize]) else {
            return Ok(());
        };
        let name_of = |s: Sym| self.w.name(self.w.syms[s].name);
        let (by, f) = (name_of(o.by), name_of(f));
        let name = self.w.name(param.name);
        let mut what = text!("nothing in the parameters of '{f}' says what '{name}' of '{by}' is");
        let attr = self.w.name(o.kind.attribute(&self.w.attrs));
        let mut help = text!("write '[{attr}({by}<...>)]' on '{f}' instead, with the arguments");
        if !matches!(e, Unsolved::Missing { .. }) {
            what.push_str(", and its default does not fulfil the constraints");
            help = text!("give '{name}' a default that does, or {help}");
        }
        self.report(Diag::error(31151, at, what).help(help));
        Ok(())
    }
    /// Says why a function does not have the parameters of a derivative.
    fn report_misfit(&mut self, m: Misfit, args: &[NodeId], by: Option<Sym>, at: Span) -> Res<()> {
        let types: List<TermId> = args.iter().map(|&a| self.ty(a)).collect();
        let mut wanted = Text::new();
        for (i, &t) in types.iter().enumerate() {
            wanted.push_str(if i > 0 { ", " } else { "" });
            wanted.push_str(&self.show(t));
        }
        let d = match m {
            Misfit::Argument(i, have) => {
                let (mut want, mut have) = (self.show(types[i]), self.show(have));
                if by.is_none() {
                    core::mem::swap(&mut want, &mut have);
                }
                self.report(Diag::error(
                    30019,
                    at,
                    text!("a value of type '{have}' is needed here, but this is '{want}'"),
                ));
                Diag::error(
                    31149,
                    at,
                    text!(
                        "parameter {i} of the derivative does not fit: '{want}' and '{have}' are different types"
                    ),
                )
            }
            Misfit::Generics => Diag::error(
                31151,
                at,
                "the generic parameters do not follow from the types of the parameters",
            ),
            Misfit::Count if by.is_none() => Diag::error(
                31150,
                at,
                text!("a derivative of this function has other parameters than ({wanted})"),
            ),
            Misfit::Count => Diag::error(
                31150,
                at,
                text!("the derivative has other parameters than ({wanted})"),
            ),
            Misfit::Many if by.is_some() => Diag::error(
                31150,
                at,
                text!("no function with this name has the parameters ({wanted})"),
            ),
            Misfit::Many => Diag::error(
                31147,
                at,
                text!("no function with this name has a derivative with the parameters ({wanted})"),
            ),
        };
        let d = match by {
            Some(by) => {
                let place = self.w.syms[by].span;
                d.note(place, "this is the derivative that is named")
            }
            None => d,
        };
        self.report(
            d.help("both functions need parameters and generic parameters that belong together"),
        );
        Ok(())
    }
    /// A method that is the derivative of a method receives `this` as that one does. Only for others `this` is a parameter with a mode to compare.
    fn pass_this_alike(&self, wanted: &mut [Param], have: &[Param]) {
        if let (Some(w), Some(h)) = (wanted.first_mut(), have.first())
            && w.name == self.w.attrs.this
            && h.name == self.w.attrs.this
        {
            w.pass = h.pass;
        }
    }
    /// A derivative has to receive every parameter as a derivative does that is made from the function.
    fn check_params(&mut self, wanted: &[Param], have: &[Param], at: Span) -> Res<()> {
        for (i, (w, h)) in wanted.iter().zip(have).enumerate() {
            let which = match h.name.is_none() {
                true => text!("parameter {}", i + 1),
                false => text!("the parameter '{}'", self.w.name(h.name)),
            };
            // A call may convert its arguments, but nobody would do that here.
            if !self.w.equal(self.cx, w.ty, h.ty)? {
                let (want, got) = (self.show(w.ty), self.show(h.ty));
                let d = Diag::error(
                    31149,
                    at,
                    text!(
                        "{which} of the derivative has the type '{got}', but needs the type '{want}'"
                    ),
                );
                self.report(d.help(text!("declare it as '{want}'")));
                continue;
            }
            if w.pass == h.pass {
                continue;
            }
            let ty = self.show(w.ty);
            let (want, got) = (pass_name(w.pass), pass_name(h.pass));
            let d = Diag::error(
                31149,
                at,
                text!(
                    "{which} of the derivative is passed as '{got}', but has to be passed as '{want}'"
                ),
            );
            self.report(d.help(text!("declare it as '{want} {ty}'")));
        }
        Ok(())
    }
    /// A derivative has to return what a derivative returns that is made from the function. `at` is the place in its declaration.
    fn check_result(&mut self, kind: Custom, at: Span, wanted: TermId, have: TermId) -> Res<()> {
        // What goes the way back gives its results to its parameters, so nobody gets what it returns.
        if kind == Custom::Backward || self.w.equal(self.cx, wanted, have)? {
            return Ok(());
        }
        let number = if kind == Custom::Primal { 38105 } else { 38106 };
        let (want, have) = (self.show(wanted), self.show(have));
        self.report(
            Diag::error(
                number,
                at,
                text!("this derivative returns '{have}', but has to return '{want}'"),
            )
            .help(text!("declare the result as '{want}'")),
        );
        Ok(())
    }
    /// What takes the place of a function in derivatives needs those derivatives.
    fn check_level(&mut self, kind: Custom, f: Sym, by: Sym, at: Span) {
        if kind != Custom::Primal || self.w.marked_level(by) >= self.w.marked_level(f) {
            return;
        }
        let name = text!("{}", self.w.sym_name(by));
        self.report(
            Diag::error(
                31158,
                at,
                text!("'{name}' has fewer derivatives than the function that it stands for"),
            )
            .help(text!("write '[Differentiable]' in front of '{name}', or '[TreatAsDifferentiable]' if the derivative is zero")),
        );
    }
    /// What takes the place of a function also has to have derivatives for the same values.
    fn check_roles(&mut self, kind: Custom, f: Sym, by: Sym) -> Res<()> {
        if kind != Custom::Primal {
            return Ok(());
        }
        let (a, b) = (self.w.sig(f)?, self.w.sig(by)?);
        let (a, b) = (&self.w.sig_table[a], &self.w.sig_table[b]);
        let mut pairs: List<(TermId, bool)> = List::new();
        for (p, q) in a.params.iter().zip(&b.params) {
            pairs.push((p.ty, p.no_diff == q.no_diff));
        }
        pairs.push((a.result, a.no_diff_result == b.no_diff_result));
        if a.this.is_some() {
            pairs.push((a.this_type, a.no_diff_this == b.no_diff_this));
        }
        for (ty, is_same) in pairs {
            if !is_same && self.w.role(self.cx, ty, false)? != Role::Plain {
                let (f, name) = (
                    text!("{}", self.w.sym_name(f)),
                    text!("{}", self.w.sym_name(by)),
                );
                let at = self.w.syms[by].span;
                self.report(
                    Diag::error(
                        38105,
                        at,
                        text!("'{name}' has derivatives for other values than '{f}', which it stands for"),
                    )
                    .help("write 'no_diff' and '[NoDiffThis]' for both or for none"),
                );
                return Ok(());
            }
        }
        Ok(())
    }
    /// A function can only have one derivative of a kind that is written at the function itself.
    fn check_double(&mut self, kind: Custom, f: Sym, at: Span) {
        let name = kind.attribute(&self.w.attrs);
        let d = &self.w.syms[f];
        let (place, ast) = (d.span, &self.w.units[d.unit].ast);
        if name.is_none() || ast.attr(d.decl, name).is_none() {
            return;
        }
        let (f, name) = (
            text!("{}", self.w.sym_name(f)),
            text!("{}", self.w.name(name)),
        );
        self.report(
            Diag::error(31146, at, text!("'{f}' has '[{name}]' already"))
                .note(place, text!("'{f}' is declared here"))
                .help("leave out one of the two attributes"),
        );
    }
}

pub(crate) fn pass_name(p: Pass) -> &'static str {
    match p.text().trim_end() {
        "" => "in",
        name => name,
    }
}
/// Whether both functions belong to the same value.
fn kind_keeps_this(kind: Custom) -> bool {
    matches!(kind, Custom::Apply | Custom::Primal)
}

impl Fx<'_> {
    pub(crate) fn is_apply(&self, e: ExprId) -> bool {
        matches!(
            self.ast.exprs[e],
            Expr::Special {
                what: Special::ApplyForBwd,
                ..
            }
        )
    }
    /// `__apply(f)` without arguments behind it, which chooses no function.
    pub(crate) fn apply_without_call(&mut self, f: ExprId, span: Span) -> Res<NodeId> {
        let at = self.w.sources.first_word(span);
        if self.w.units[self.unit].options.experimental {
            let what =
                "'__apply(...)' is no value, because the arguments decide which function it is";
            let d = Diag::error(30130, at, what);
            self.report(d.help("call it at once, as in '__apply(f)(x)'"));
            return Ok(self.error_node(span));
        }
        let what = "'__apply' is experimental, so this is only the function inside";
        self.report(Diag::warning(30132, at, what).help("compile with '-experimental-feature'"));
        self.expr(f)
    }
}
