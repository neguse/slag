//! Functions that a program gives in place of what would be made from another function.
//!
//! Either the function names them, as in `[ForwardDerivative(g)]`, or they name the function, as in `[ForwardDerivativeOf(f)]` and `__func_extension fwd_diff(f)(...)`.
//! In both cases overload resolution finds the other side: the call that is tried has the parameters that the derivative must have.

use crate::check::Fx;
use crate::diff::Derived;
use crate::infer::Infer;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Name, Span, text};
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
    /// What has been said about a function by others.
    fn offers_for(&self, f: Sym) -> List<Offer> {
        let name = match self.kind(f) {
            Kind::Get => self.attrs.get,
            Kind::Set => self.attrs.set,
            Kind::RefGet => self.attrs.ref_,
            _ => self.syms[f].name,
        };
        self.offers.get(&name).cloned().unwrap_or_default()
    }
    /// Finds everything that a function says about others or names for itself, so that mistakes in it are reported.
    pub(crate) fn check_customs(&mut self, f: Sym) -> Res<()> {
        for kind in Custom::ALL {
            self.named_custom(kind, f)?;
        }
        let ast = self.ast_of(f);
        let d = self.syms[f].decl;
        let mut targets = List::new();
        targets.extend(extension_target(&ast, d));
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
    /// The function that an attribute of `f` names, with the parameters of `f`.
    fn named_custom(&mut self, kind: Custom, f: Sym) -> Res<Option<TermId>> {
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
        let t = self.custom_fact((kind, f, e), |fx| fx.find_derivative(kind, f, e))?;
        Ok(Some(t))
    }
    /// The function that another one belongs to, with the parameters of that other one.
    fn offer_target(&mut self, o: Offer) -> Res<TermId> {
        self.custom_fact((o.kind, o.by, o.target), |fx| fx.find_original(o))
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
        let r = self.settle(|w| find(&mut Fx::for_decl(w, key.1)?));
        self.customs.insert(key, r.map_or(Fact::Open, Fact::Done));
        r
    }

    /// Whether the program gives something of this kind for a function, at least for some generic arguments.
    pub(crate) fn has_custom(&mut self, kind: Custom, f: Sym) -> Res<bool> {
        if self.named_custom(kind, f)?.is_some() {
            return Ok(true);
        }
        for o in self.offers_for(f) {
            if o.kind == kind && self.offer_target(o)?.head(self) == Some(f) {
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// What the program gives for a function with these arguments. An error term when it is wrong, which has been reported.
    pub fn custom(&mut self, kind: Custom, func: TermId) -> Res<Option<TermId>> {
        let Term::Ref { sym, args } = self.terms.get(func) else {
            return Ok(None);
        };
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
        let g = self.generics(by)?;
        let of = self.generics(f)?;
        let mut infer = Infer::new(self, g);
        infer.exact = true;
        let (known, args) = (
            List::from(self.terms.list(known)),
            List::from(self.terms.list(args)),
        );
        for (i, (&k, &a)) in known.iter().zip(&args).enumerate() {
            // The same type can have several proofs, and which one it is does not matter.
            if self.generics_table[of].params[i].kind.is_proof() {
                continue;
            }
            if !infer.unify(self, GenericsId(0), k, a)? {
                return Ok(None);
            }
        }
        infer
            .solve(self, GenericsId(0))
            .map(|r| r.ok().map(|s| s.args))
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
                this: None,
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
        self.expr(e)
    }
    fn accessors(&mut self, ty: ExprId, member: Name, kind: Kind) -> Res<Option<List<Cand>>> {
        let t = self.expr(ty)?;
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
    fn samples(&mut self, params: &[Param], span: Span) -> List<NodeId> {
        params
            .iter()
            .map(|p| {
                let place = if p.pass == Pass::ConstRef {
                    Place::Fixed
                } else {
                    Place::Var
                };
                let l = self.declare_local(Name::NONE, p.ty, p.span, place, None);
                self.local_node(l, span)
            })
            .collect()
    }
    /// The candidate that takes these arguments. An error node when there is none, which has been reported.
    fn chosen(&mut self, cands: List<Cand>, args: &[NodeId], span: Span) -> Res<TermId> {
        if cands.is_empty() {
            return Ok(TermId::ERROR);
        }
        let n = self.resolve(cands, args, span, span)?;
        Ok(match self.t.nodes[n].kind {
            NodeKind::Call { func, .. } | NodeKind::Access { member: func, .. } => func,
            _ => TermId::ERROR,
        })
    }
    /// Finds `g` in `[ForwardDerivative(g)]`.
    fn find_derivative(&mut self, kind: Custom, f: Sym, e: ExprId) -> Res<TermId> {
        let span = self.ast.expr_spans[e];
        let n = self.function_name(e)?;
        if self.is_error(n) {
            return Ok(TermId::ERROR);
        }
        let NodeKind::Overload(set) = self.t.nodes[n].kind else {
            let d = Diag::error(
                31148,
                span,
                "this is no function that can be the derivative",
            );
            self.report(d.help("name a function in this attribute"));
            return Ok(TermId::ERROR);
        };
        let mut params = match kind.derived() {
            Some(how) => {
                let cx = self.w.generics(f)?;
                self.w.derived_sig(how, f, cx, None)?.params
            }
            None => self.w.params_with_this(f)?,
        };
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
        let mut cands = List::new();
        let mut this = None;
        for c in List::from(self.t.cands(set)) {
            if !matches!(self.w.kind(c.sym), Kind::Func) {
                continue;
            }
            let sig = self.w.sig(c.sym)?;
            if self.w.sig_table[sig].this.is_some() && this.is_none() && !params.is_empty() {
                let first = params[0];
                this = self.samples(&[first], span).first().copied();
            }
            cands.push(Cand {
                this,
                given: if c.given.is_empty() { given } else { c.given },
                ..c
            });
        }
        if this.is_some() {
            // `this` has to be the same value for both, so it is no argument.
            params.remove(0);
        }
        let args = self.samples(&params, span);
        let t = self.chosen(cands, &args, span)?;
        if let Some(by) = t.head(self.w) {
            let mut have = self.w.params_with_this(by)?;
            if this.is_some() && !have.is_empty() {
                have.remove(0);
            }
            self.check_passes(&params, &have, span);
        }
        Ok(t)
    }
    /// Finds `f` in `[ForwardDerivativeOf(f)]` and `__func_extension fwd_diff(f)(...)`.
    fn find_original(&mut self, o: Offer) -> Res<TermId> {
        let span = self.ast.expr_spans[o.target];
        let n = self.function_name(o.target)?;
        if self.is_error(n) {
            return Ok(TermId::ERROR);
        }
        let NodeKind::Overload(set) = self.t.nodes[n].kind else {
            let d = Diag::error(
                31147,
                span,
                "this is no function that can have a derivative",
            );
            self.report(d.help("name a function in this attribute"));
            return Ok(TermId::ERROR);
        };
        let mut params = self.w.params_with_this(o.by)?;
        let sig = self.w.sig(o.by)?;
        let has_this = self.w.sig_table[sig].this.is_some();
        let mut this = None;
        if kind_keeps_this(o.kind) && has_this && !params.is_empty() {
            let first = params.remove(0);
            this = self.samples(&[first], span).first().copied();
        }
        let args = self.samples(&params, span);
        let mut cands = List::new();
        for c in List::from(self.t.cands(set)) {
            let kind = self.w.kind(c.sym);
            if !matches!(kind, Kind::Func | Kind::Ctor) && !kind.is_accessor() {
                continue;
            }
            if self.w.is_extension(o.by)
                && let Some(how) = o.kind.derived()
                && let Some(args) = self.written_args(c)?
            {
                let have = self.w.derived_sig(how, c.sym, self.cx, Some(args))?;
                let mut same = have.params.len() == params.len();
                for (a, b) in have.params.iter().zip(&params) {
                    same = same && self.w.equal(self.cx, a.ty, b.ty)?;
                }
                if same {
                    self.check_passes(&have.params, &params, span);
                    return Ok(self.w.terms.add(Term::Ref { sym: c.sym, args }));
                }
            }
            let sym = match o.kind.derived() {
                Some(how) => self.w.derived(how, c.sym)?,
                None => c.sym,
            };
            cands.push(Cand { sym, this, ..c });
        }
        let t = self.chosen(cands, &args, span)?;
        let Some(sym) = t.head(self.w) else {
            return Ok(TermId::ERROR);
        };
        let mut wanted = self.w.params_with_this(sym)?;
        if this.is_some() && !wanted.is_empty() {
            wanted.remove(0);
        }
        self.check_passes(&wanted, &params, span);
        let original = self.w.origin(sym).map_or(sym, |(_, f)| f);
        Ok(match self.w.terms.get(t) {
            Term::Ref { args, .. } => self.w.terms.add(Term::Ref {
                sym: original,
                args,
            }),
            _ => {
                let d = Diag::error(
                    31152,
                    span,
                    "a function that an interface requires cannot have a derivative of its own",
                );
                self.report(d.help("give the derivative for the function of a type"));
                TermId::ERROR
            }
        })
    }
    /// A derivative has to pass every parameter as a derivative does that is made from the function.
    fn check_passes(&mut self, wanted: &[Param], have: &[Param], span: Span) {
        for (i, (w, h)) in wanted.iter().zip(have).enumerate() {
            if w.pass == h.pass {
                continue;
            }
            let ty = self.show(w.ty);
            let (want, got) = (pass_name(w.pass), pass_name(h.pass));
            let d = Diag::error(
                31149,
                span,
                text!(
                    "parameter {i} of the derivative is passed as '{got}', but has to be passed as '{want}'"
                ),
            );
            self.report(d.help(text!("declare it as '{want} {ty}'")));
        }
    }
}

fn pass_name(p: Pass) -> &'static str {
    match p.text().trim_end() {
        "" => "in",
        name => name,
    }
}
/// Whether both functions belong to the same value.
fn kind_keeps_this(kind: Custom) -> bool {
    matches!(kind, Custom::Apply | Custom::Primal)
}
