//! Statements, and the bodies of functions.

use crate::check::{Catches, Entry, Fx, Jump};
use crate::convert::Site;
use crate::repeat::{Repeat, conflict, infers_type, was_declared};
use crate::storage::Variable;
use crate::tree::*;
use crate::unreached::unreached;
use crate::world::*;
use slag_base::{Diag, List, Name, Shared, Span, text};
use slag_ir::{Calc, ListId, Pass, Scalar, Sym, Term, TermId, flags};
use slag_syntax::{
    Ast, BinaryOp, DeclId, DeclKind, Expr, ExprId, ItemId, ModKind, Modifier, NameClass, Oracle,
    Stmt, StmtId, Word,
};

/// How often `$for` may repeat its body.
const MAX_REPEATED: i64 = 1 << 12;

/// Answers the parser of a body from the names that are declared around it.
pub(crate) struct Around<'a> {
    pub(crate) w: &'a World,
    pub(crate) scope: Sym,
    /// Expressions after which `<` compares.
    pub(crate) comparisons: &'a [Span],
}

impl Around<'_> {
    pub(crate) fn class(&self, syms: &[Sym]) -> Option<NameClass> {
        let mut found = None;
        for &s in syms {
            let (c, k) = (found.get_or_insert(NameClass::default()), self.w.kind(s));
            c.is_type |= k.is_type();
            c.is_generic |= self.w.has(s, flag::HAS_GENERICS)
                || matches!(
                    k,
                    Kind::Func | Kind::Struct | Kind::Class | Kind::Enum | Kind::Interface
                );
        }
        found
    }
    /// What a scope declares under a name, whether somebody has read it or not.
    fn declared(&self, s: Sym, name: Name) -> Option<NameClass> {
        self.class(self.w.named_in(s, name))
            .or_else(|| self.w.class_in_image(s, name))
    }
    fn param(&self, s: Sym, name: Name) -> Option<NameClass> {
        let d = &self.w.syms[s];
        if d.kind == Kind::Base || self.w.is_made(s) {
            return None;
        }
        let ast = &self.w.units[d.unit].ast;
        let decl = &ast.decls[d.decl];
        let inner = ast.members(decl.members).iter();
        if inner
            .chain(ast.members(decl.params))
            .any(|&p| ast.decls[p].kind == DeclKind::Param && ast.decls[p].name == name)
        {
            return Some(NameClass::default());
        }
        let p = ast
            .members(ast.decls[d.decl].generics)
            .iter()
            .map(|&p| &ast.decls[p])
            .find(|p| p.name == name)?;
        Some(NameClass {
            is_type: matches!(p.kind, DeclKind::TypeParam | DeclKind::TypePackParam),
            is_generic: false,
        })
    }
    /// The members of a type, and those that it gets from elsewhere as far as that is known already.
    fn member(&self, s: Sym, name: Name, depth: u32) -> Option<NameClass> {
        let direct = self.declared(s, name);
        if direct.is_some() || depth == 0 {
            return direct;
        }
        let around = self
            .w
            .children_of(s)
            .iter()
            .copied()
            .filter(|&b| self.w.kind(b) == Kind::Base)
            .chain((self.w.kind(s) == Kind::Extension).then_some(s));
        for b in around {
            if let Some(Fact::Done(t)) = self.w.types.get(&b)
                && let Some((head, _)) = self.w.head_read(*t)
                && head != s
                && let Some(c) = self.member(head, name, depth - 1)
            {
                return Some(c);
            }
        }
        None
    }
}

impl Oracle for Around<'_> {
    fn is_compared(&self, value: Span) -> bool {
        self.comparisons.contains(&value)
    }
    fn classify(&mut self, name: Name) -> Option<NameClass> {
        let mut s = self.scope;
        while !s.is_none() {
            if let Some(c) = self.param(s, name).or_else(|| self.member(s, name, 4)) {
                return Some(c);
            }
            if let Some(Some(l)) = self.w.opened.get(&s) {
                for &ns in l.iter() {
                    if let Some(c) = self.declared(ns, name) {
                        return Some(c);
                    }
                }
            }
            s = self.w.syms[s].parent;
        }
        let from = self.w.module_of(self.scope);
        self.w
            .imported(from)
            .iter()
            .chain(self.w.libraries(from).iter())
            .find_map(|&m| self.declared(self.w.modules[m].root, name))
    }
}

impl World {
    /// Runs the parser on code that sees the names of `scope`.
    pub(crate) fn parse_within<T>(
        &mut self,
        scope: Sym,
        comparisons: &[Span],
        parse: impl FnOnce(&mut Around, &mut slag_syntax::Context) -> Res<T>,
    ) -> Res<T> {
        // What `using` opens and what a type of the library contains has to be there before the parser asks for names.
        let mut p = scope;
        while !p.is_none() {
            self.opened_by(p)?;
            if self.kind(p) == Kind::Extension
                && let Some(&Fact::Done(t)) = self.types.get(&p)
            {
                self.head(t);
            }
            p = self.syms[p].parent;
        }
        // The parser writes to these parts of the session while it reads the rest.
        let mut names = core::mem::take(&mut self.names);
        let mut sources = core::mem::take(&mut self.sources);
        let mut diags = core::mem::take(&mut self.diags);
        let mut meter = core::mem::take(&mut self.meter);
        let parsed = {
            let mut around = Around {
                w: self,
                scope,
                comparisons,
            };
            let mut cx = slag_syntax::Context {
                names: &mut names,
                sources: &mut sources,
                diags: &mut diags,
                meter: &mut meter,
            };
            parse(&mut around, &mut cx)
        };
        self.names = names;
        self.sources = sources;
        self.diags = diags;
        self.meter = meter;
        parsed
    }
    /// Checks the body of a function. `None` when it has none.
    pub fn check_body(&mut self, s: Sym) -> Res<Option<Checked>> {
        let outer = core::mem::replace(&mut self.checked, s);
        let r = self.check_body_of(s);
        self.checked = outer;
        r
    }
    fn check_body_of(&mut self, s: Sym) -> Res<Option<Checked>> {
        if let Some(checked) = self.read_ahead.get_mut(&s).and_then(Option::take) {
            return Ok(Some(checked));
        }
        if let Some(checked) = self.lambda_bodies.get(&s).cloned() {
            self.record_uses(s, &checked)?;
            return Ok(Some(checked));
        }
        if let Some(&made) = self.made.get(&s) {
            let checked = self.check_made(s, made)?;
            self.record_uses(s, &checked)?;
            return Ok(Some(checked));
        }
        let Some(range) = self.decl(s).body else {
            return Ok(None);
        };
        if self.is_unwritten(s) {
            return Ok(None);
        }
        let (tokens, options) = {
            let u = &self.units[self.syms[s].unit];
            (u.tokens.clone(), u.options)
        };
        // Whether `a.b < c > (d)` compares depends on the type of `a.b`, which is not known when the body is read.
        // It is then read again with the answer. This is rare enough to do the work twice.
        let mut comparisons = List::new();
        let messages = self.diags.len();
        loop {
            let (ast, root) = self.parse_within(s, &comparisons, |around, cx| {
                slag_syntax::parse_body(&tokens, range, options, around, cx)
            })?;
            let known = comparisons.len();
            let outer = core::mem::replace(&mut self.comparisons, comparisons);
            let reading = core::mem::replace(&mut self.reading, known as u32);
            let checked = self.check_statements(s, ast, root);
            comparisons = core::mem::replace(&mut self.comparisons, outer);
            self.reading = reading;
            if comparisons.len() == known {
                let checked = checked?;
                self.record_uses(s, &checked)?;
                return Ok(Some(checked));
            }
            checked?;
            self.diags.truncate(messages);
        }
    }
    fn check_statements(&mut self, s: Sym, ast: Ast, root: StmtId) -> Res<Checked> {
        let mut fx = Fx::for_decl(self, s)?;
        fx.needs_values = true;
        let params = fx.enter_function(s)?;
        let unreached = match fx.w.has(s, flag::LIBRARY) {
            true => List::new(),
            false => unreached(&ast, root),
        };
        fx.ast = Shared::new(ast);
        fx.body = Some((s, fx.w.reading));
        let root = fx.stmt(root)?;
        let root = fx.with_result(root, fx.w.syms[s].span);
        fx.report_uncovered();
        let tree = core::mem::take(&mut fx.t);
        fx.check_declared()?;
        Ok(Checked {
            tree,
            params,
            root: Some(root),
            value: None,
            unreached,
        })
    }
    /// Checks the initial value of a variable or field.
    pub fn check_init(&mut self, s: Sym) -> Res<Option<Checked>> {
        let Some(e) = self.decl(s).init else {
            return Ok(None);
        };
        let ty = self.type_of(s)?;
        self.check_value(s, e, ty).map(Some)
    }
    /// The function that gives what a `static` variable starts with, or a field or the base of a struct in a constructor. `None` leaves it undefined.
    pub fn start_function(&mut self, part: Sym) -> Res<Option<Sym>> {
        let has_value = matches!(self.kind(part), Kind::Field | Kind::Global);
        let made = if has_value && self.decl(part).init.is_some() {
            Made::Init(part)
        } else if self.check_start(part)?.is_some() {
            Made::Start(part)
        } else {
            return Ok(None);
        };
        self.value_function(made).map(Some)
    }
    /// A field without a value of its own starts with what a variable of its type starts with. A base is made without arguments, if that is possible.
    pub(crate) fn check_start(&mut self, part: Sym) -> Res<Option<Checked>> {
        let ty = self.type_of(part)?;
        let span = self.syms[part].span;
        let is_base = self.kind(part) == Kind::Base;
        let mut fx = Fx::for_decl(self, part)?;
        // The bits of fields that a constructor leaves out are zero.
        if fx.w.is_shared_by_bits(part) {
            let n = fx.node(NodeKind::Zero, ty, span);
            return Ok(Some(Checked {
                value: Some(n),
                tree: core::mem::take(&mut fx.t),
                ..Checked::default()
            }));
        }
        let is_zeroed = match fx.w.kind(part) {
            Kind::Global => fx.asks_for_zeros(),
            _ => fx.is_given_by_struct(part)?,
        };
        let value = match fx.start_value(ty, is_zeroed, span)? {
            // A base whose constructors need arguments stays as it is.
            None if is_base && fx.starts_itself(ty)? => Some(fx.default_value(ty, span)?),
            v => v,
        };
        Ok(value.map(|n| Checked {
            value: Some(n),
            tree: core::mem::take(&mut fx.t),
            ..Checked::default()
        }))
    }
    /// Whether the default value of a parameter depends on the value that the function belongs to.
    pub(crate) fn default_reads_this(&mut self, s: Sym, index: u32) -> Res<bool> {
        let sig = self.sig(s)?;
        if self.sig_table[sig].this.is_none() || self.has(s, flag::LIBRARY) {
            return Ok(false);
        }
        // What is wrong with it is reported when its function is checked.
        let before = core::mem::take(&mut self.diags);
        let checked = self.check_default(s, index);
        self.diags = before;
        let is_this = |(_, n): (NodeId, &Node)| matches!(n.kind, NodeKind::This);
        Ok(checked?.is_some_and(|c| c.tree.nodes.iter().any(is_this)))
    }
    /// Checks the default value of a parameter.
    pub fn check_default(&mut self, s: Sym, index: u32) -> Res<Option<Checked>> {
        let sig = self.sig(s)?;
        let p = self.sig_table[sig].params[index as usize];
        let init = p.decl.and_then(|d| self.ast_of(s).decls[d].init);
        let this = self.sig_table[sig].this;
        match init {
            Some(e) => self.check_value_with(s, e, p.ty, this).map(Some),
            None => Ok(None),
        }
    }
    fn check_value(&mut self, s: Sym, e: ExprId, ty: TermId) -> Res<Checked> {
        self.check_value_with(s, e, ty, None)
    }
    /// `this` is how the value to which the expression belongs is received, if there is one.
    fn check_value_with(
        &mut self,
        s: Sym,
        e: ExprId,
        ty: TermId,
        this: Option<Pass>,
    ) -> Res<Checked> {
        let ty = self.type_for_values(ty)?;
        let mut fx = Fx::for_decl(self, s)?;
        // What is wrong with the type has been said, and is the reason for all the rest.
        fx.needs_values = !ty.is_error();
        if let (Some(pass), Some(owner)) = (this, fx.w.owner(s)) {
            let place = match pass.writes() {
                true => Place::Var,
                false => Place::Fixed,
            };
            fx.this = Some((owner, place));
        }
        let n = fx.value_for(e, ty)?;
        let n = fx.convert(n, ty, Site::Implicit)?;
        fx.report_uncovered();
        Ok(Checked {
            value: Some(n),
            tree: core::mem::take(&mut fx.t),
            ..Checked::default()
        })
    }
    /// The body of a function that nobody wrote.
    fn check_made(&mut self, s: Sym, made: Made) -> Res<Checked> {
        let value = match made {
            Made::Default(f, i) => Some(self.check_default(f, i)?),
            Made::Init(v) => {
                let before = self.diags.errors();
                let checked = self.check_init(v)?;
                if let Some(c) = checked.as_ref().filter(|_| self.diags.errors() == before) {
                    self.check_is_fixed(v, c)?;
                }
                Some(checked)
            }
            Made::Start(part) => self.check_start(part)?.map(Some),
            _ => None,
        };
        if let Some(value) = value {
            let mut checked = value.unwrap_or_default();
            let step = Step::Return(checked.value.take());
            checked.root = Some(checked.tree.steps.push(step));
            checked.tree.step_locs.push(self.syms[s].span.start);
            return Ok(checked);
        }
        let sig = self.sig(s)?;
        let sig = self.sig_table[sig].clone();
        let SymData { span, name, .. } = self.syms[s];
        let mut fx = Fx::for_decl(self, s)?;
        let params = fx.enter_function(s)?;
        let args: List<NodeId> = params.iter().map(|l| fx.local_node(l, span)).collect();
        let value = match made {
            Made::Forward(ty, name) => {
                // What cannot work was reported where the type claims to conform, and a conversion that loses something is nothing that the user could write in another way.
                fx.quiet = true;
                fx.forwarded(s, ty, name, &args, span)?
            }
            Made::Promised(ty) => {
                fx.quiet = true;
                fx.promised_value(ty, span)?
            }
            Made::Call(ty) => fx.call_struct(ty, &args, span)?,
            Made::Zero(ty) => fx.made_zero(ty, sig.result, span)?,
            Made::Sum(ty) => fx.made_sum(ty, sig.result, &args, span)?,
            Made::Identical(ty) => fx.made_identical(ty, name, &args, span)?,
            Made::Hash(ty) => fx.made_hash(ty, name, sig.result, span)?,
            Made::Default(..)
            | Made::Init(_)
            | Made::Start(_)
            | Made::Derived(..)
            | Made::Given(..)
            | Made::Through(_) => fx.error_node(span),
        };
        let root = if sig.result == TermId::VOID {
            fx.step(Step::Expr(value))
        } else {
            let v = fx.convert(value, sig.result, Site::Implicit)?;
            fx.step(Step::Return(Some(v)))
        };
        Ok(Checked {
            tree: core::mem::take(&mut fx.t),
            params,
            root: Some(root),
            ..Checked::default()
        })
    }
}

/// What a member that was made for a requirement finds in the type.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Forwarded {
    /// What the type has under the name, with its arguments.
    /// `None` when nothing there can be used in this way, or when there is no declaration, as for the elements of an array.
    pub member: Option<(Sym, ListId)>,
    /// The function or accessor that cannot do what the requirement says, and why.
    pub unfit: Option<(Sym, Unfit)>,
}

/// What keeps a member from doing what a requirement says.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Unfit {
    /// Nothing under the name can be used with what the requirement passes.
    Unusable,
    /// A parameter is passed in another way.
    Passing,
    /// It has this type, which does not become the one that is asked for.
    Type(TermId),
    /// It has no accessor of this kind.
    Lacks(Kind),
    /// It cannot be set, or not without changing the value that it belongs to.
    Fixed,
}

impl World {
    pub(crate) fn forwards(&mut self, s: Sym) -> Res<Forwarded> {
        let mut found = Forwarded {
            member: None,
            unfit: None,
        };
        let Some(&made) = self.made.get(&s) else {
            return Ok(found);
        };
        if matches!(self.kind(s), Kind::Property | Kind::Subscript) {
            for a in self.accessors(s) {
                let one = self.forwards(a)?;
                found.member = found.member.or(one.member);
                found.unfit = found.unfit.or(one.unfit);
            }
            return Ok(found);
        }
        let sig = self.sig(s)?;
        let sig = self.sig_table[sig].clone();
        let span = self.syms[s].span;
        let mut fx = Fx::for_decl(self, s)?;
        fx.quiet = true;
        let params = fx.enter_function(s)?;
        let args: List<NodeId> = params.iter().map(|l| fx.local_node(l, span)).collect();
        let (n, stored) = match made {
            Made::Forward(ty, name) => fx.forwarded_to(s, ty, name, &args, span)?,
            Made::Promised(ty) => (fx.promised_value(ty, span)?, None),
            _ => return Ok(found),
        };
        found.member = fx.member_of_use(n);
        let unfit = fx.unfit(s, &sig, n, stored, found.member)?;
        found.unfit = unfit.map(|why| (s, why));
        Ok(found)
    }
}

impl Fx<'_> {
    /// The declaration that a call or the name of a variable means.
    fn member_of_use(&self, n: NodeId) -> Option<(Sym, ListId)> {
        let t = match self.t.nodes[n].kind {
            NodeKind::Try { call, .. } | NodeKind::Comma(_, call) => {
                return self.member_of_use(call);
            }
            NodeKind::Field { base, field } => {
                let owner = self.w.head_read(self.ty(base));
                return Some((field, owner.map_or(ListId::EMPTY, |(_, args)| args)));
            }
            NodeKind::Call { func: t, .. }
            | NodeKind::Access { member: t, .. }
            | NodeKind::Global(t) => t,
            _ => return None,
        };
        match self.w.terms.get(t) {
            Term::Ref { sym, args } => Some((sym, args)),
            _ => None,
        }
    }
    /// What keeps `n`, the use of a member, from doing all that the requirement behind `s` says. `stored` is what a `set` puts there.
    fn unfit(
        &mut self,
        s: Sym,
        sig: &Sig,
        n: NodeId,
        stored: Option<NodeId>,
        member: Option<(Sym, ListId)>,
    ) -> Res<Option<Unfit>> {
        if self.is_error(n) {
            return Ok(Some(Unfit::Unusable));
        }
        let node = self.t.nodes[n];
        if let Some(v) = stored {
            if !self.has_accessor(n, &[Kind::Set, Kind::RefGet]) {
                return Ok(Some(Unfit::Lacks(Kind::Set)));
            }
            let held = self.w.held_by_atomic(node.ty).unwrap_or(node.ty);
            if self.cost_of(v, held, Site::Implicit)?.is_none() {
                return Ok(Some(Unfit::Type(node.ty)));
            }
            let n = self.store(n, v, node.span)?;
            return Ok(self.is_error(n).then_some(Unfit::Fixed));
        }
        // Whoever gets a place writes there, so neither another type nor a copy would do.
        if self.w.kind(s) == Kind::RefGet {
            return Ok(if !self.w.same_type(node.ty, sig.result) {
                Some(Unfit::Type(node.ty))
            } else if !self.has_accessor(n, &[Kind::RefGet]) {
                Some(Unfit::Lacks(Kind::RefGet))
            } else {
                (node.place != Place::Var).then_some(Unfit::Fixed)
            });
        }
        let fits = if sig.result == TermId::VOID {
            // Nobody would get what the member returns.
            node.ty == TermId::VOID
        } else if !self.has_accessor(n, &[Kind::Get, Kind::RefGet]) {
            return Ok(Some(Unfit::Lacks(Kind::Get)));
        } else {
            let v = self.convert(n, sig.result, Site::Implicit)?;
            !self.is_error(v)
        };
        if !fits {
            return Ok(Some(Unfit::Type(node.ty)));
        }
        let is_alike = self.passes_in_the_same_way(s, sig, member)?;
        Ok((!is_alike).then_some(Unfit::Passing))
    }
    /// Whether a function takes its parameters in the ways that a requirement promises.
    ///
    /// A call would hide that it leaves a result unset, or changes something that the caller never sees.
    /// What an accessor gets is only read, so there it does not matter.
    fn passes_in_the_same_way(
        &mut self,
        s: Sym,
        wanted: &Sig,
        member: Option<(Sym, ListId)>,
    ) -> Res<bool> {
        let is_function = |s| matches!(self.w.kind(s), Kind::Func | Kind::Ctor);
        let Some((sym, args)) = member.filter(|&(m, _)| is_function(m)) else {
            return Ok(true);
        };
        let has = self.w.sig(sym)?;
        let has = self.w.fill_sig(has, args)?;
        // A method can take the first argument of a static requirement as its `this`.
        let first = usize::from(has.this.is_some() && wanted.this.is_none());
        let has = self.w.spread_params(&has.params);
        let wanted = self.w.spread_params(&wanted.params);
        let mut pairs = has.iter().zip(wanted.iter().skip(first));
        // The function that is made here has no words of its own that would tell a reference from a borrowed value.
        Ok(pairs.all(|(p, q)| p.pass == q.pass || self.w.directions_fit(sym, p, s, q)))
    }
    /// Whether a value can be reached through one of these accessors. What is no property and no subscript needs none.
    fn has_accessor(&self, n: NodeId, kinds: &[Kind]) -> bool {
        let NodeKind::Access { member, .. } = self.t.nodes[n].kind else {
            return true;
        };
        match self.w.terms.get(member) {
            Term::Ref { sym, .. } | Term::Proj { req: sym, .. } => {
                kinds.iter().any(|&k| self.w.accessor(sym, k).is_some())
            }
            _ => true,
        }
    }
    /// Whether a type itself has a function under a name that needs no value of the type.
    fn has_static(&mut self, ty: TermId, name: Name) -> Res<bool> {
        for c in self.members(ty, None, name)? {
            if c.proof.is_none() && self.w.kind(c.sym) == Kind::Func {
                let sig = self.w.sig(c.sym)?;
                if self.w.sig_table[sig].this.is_none() {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
    /// The body of a function or accessor that was made for a requirement.
    fn forwarded(
        &mut self,
        s: Sym,
        ty: TermId,
        name: Name,
        args: &[NodeId],
        span: Span,
    ) -> Res<NodeId> {
        let (n, stored) = self.forwarded_to(s, ty, name, args, span)?;
        match stored.filter(|_| !self.is_error(n)) {
            Some(v) => self.store(n, v, span),
            None => Ok(n),
        }
    }
    /// The call of what the type has under a name. For an accessor it is the place that belongs to the name, and the value that has to be stored there.
    fn forwarded_to(
        &mut self,
        s: Sym,
        ty: TermId,
        name: Name,
        args: &[NodeId],
        span: Span,
    ) -> Res<(NodeId, Option<NodeId>)> {
        // One of the two may take a pack where the other one names each parameter.
        let (args, _) = self.spread_values(args);
        let mut args = &args[..];
        if name == self.w.attrs.ctor {
            return Ok((self.construct(ty, args, span)?, None));
        }
        // The function belongs to the interface, but it is only used for this one type.
        let place = self.this.map(|(_, place)| place);
        let mut this = place.map(|p| self.placed(NodeKind::This, ty, span, p));
        let kind = self.w.kind(s);
        if kind.is_accessor() {
            let mut stored = None;
            if let (Kind::Set, [index @ .., v]) = (kind, args) {
                (args, stored) = (index, Some(*v));
            }
            let n = match this {
                Some(this) if name == self.w.attrs.subscript => {
                    self.element_of_this(ty, this, args, span)?
                }
                _ => self.variable_of_this(ty, this, name, span)?,
            };
            return Ok((n, stored));
        }
        // A method takes the first argument of a static requirement as its `this`.
        if let [first, rest @ ..] = args
            && this.is_none()
            && self.ty(*first) == ty
            && !self.has_static(ty, name)?
        {
            (this, args) = (Some(*first), rest);
        }
        let mut cands = self.own_members(ty, this, name)?;
        if cands.is_empty() {
            return Ok((self.error_node(span), None));
        }
        // The generic arguments of the requirement may show in none of its parameters.
        let g = self.w.generics(s)?;
        let (outer, own) = (self.w.generics_table[g].outer, self.w.generics_table[g].own);
        if own > 0 {
            let given: List<NodeId> = (outer..outer + own)
                .map(|i| self.param_node(i, span))
                .collect();
            let given = self.refs(&given);
            for c in cands.iter_mut() {
                let g = self.w.generics(c.sym)?;
                if self.w.generics_table[g].own == own {
                    c.given = given;
                }
            }
        }
        let call = self.resolve(cands, args, span, span)?;
        Ok((self.pass_on(call)?, None))
    }
    /// The members with a name that a type has without an interface. What an interface has under this name can be the requirement itself.
    pub(crate) fn own_members(
        &mut self,
        ty: TermId,
        this: Option<NodeId>,
        name: Name,
    ) -> Res<List<Cand>> {
        let mut cands = self.members(ty, this, name)?;
        cands.retain(|c| c.proof.is_none());
        Ok(cands)
    }
    /// The variable or property of `this` with a name.
    fn variable_of_this(
        &mut self,
        ty: TermId,
        this: Option<NodeId>,
        name: Name,
        span: Span,
    ) -> Res<NodeId> {
        let cands = self.own_members(ty, this, name)?;
        if cands.is_empty() {
            return Ok(self.error_node(span));
        }
        let n = self.entity(cands, span)?;
        self.need_value(n)
    }
    /// What `this[args]` means.
    fn element_of_this(
        &mut self,
        ty: TermId,
        this: NodeId,
        args: &[NodeId],
        span: Span,
    ) -> Res<NodeId> {
        let name = self.w.attrs.subscript;
        let mut cands = self.own_members(ty, Some(this), name)?;
        if cands.is_empty() {
            let base = self.indexed(this)?;
            if self.is_error(base) {
                return Ok(base);
            }
            if let Some(n) = self.element(base, args, span)? {
                return Ok(n);
            }
            cands = self.own_members(self.ty(base), Some(base), name)?;
        }
        if cands.is_empty() {
            return Ok(self.error_node(span));
        }
        self.resolve(cands, args, span, span)
    }
    /// Declares the parameters and `this`.
    fn enter_function(&mut self, s: Sym) -> Res<slag_base::Range<LocalId>> {
        let sig = self.w.sig(s)?;
        let sig = self.w.sig_table[sig].clone();
        let start = self.t.locals.len() as u32;
        let ast = self.w.ast_of(s);
        let g = self.w.generics(s)?;
        let first = self.names.len();
        for p in sig.params.iter() {
            self.declare_param(g, p, &ast);
        }
        let params = List::from(&self.names[first..]);
        for (i, &(name, _)) in params.iter().enumerate() {
            if !name.is_none() && params[..i].iter().any(|&(n, _)| n == name) {
                self.names.push((name, Entry::Twice(None)));
            }
        }
        let ctor = self.w.kind(s) == Kind::Ctor;
        if let Some(owner) = self.w.owner(s)
            && (sig.this.is_some() || ctor)
        {
            let changes = match self.w.kind(s) {
                Kind::RefGet => self.w.changes_this(s),
                _ => ctor || sig.this.is_some_and(Pass::writes),
            };
            let place = if changes { Place::Var } else { Place::Fixed };
            self.this = Some((owner, place));
        } else if let Some(pass) = sig.this {
            let place = if pass.writes() {
                Place::Var
            } else {
                Place::Fixed
            };
            self.this = Some((s, place));
        }
        self.result = match ctor {
            true => TermId::VOID,
            false => self.w.type_for_values(sig.result)?,
        };
        self.throws = sig.throws;
        self.differentiable = self.w.speaks_of_derivatives(s);
        self.guards_shared = self.w.is_followed(s)?;
        Ok(slag_base::Range::new(start, self.t.locals.len() as u32))
    }
    pub(crate) fn declare_param(&mut self, g: GenericsId, p: &Param, ast: &Ast) {
        let fixed = p.pass == Pass::ConstRef
            || p.pass == Pass::In && self.w.is_class(p.ty)
            || p.decl.is_some_and(|d| {
                ast.has(d, Word::Const) || ast.decls[d].is_modern && !p.pass.writes()
            });
        let place = if fixed { Place::Fixed } else { Place::Var };
        let function = self.w.function_of_param(g, p);
        let function = function.map(|i| self.w.terms.param(i));
        let l = self.declare_local(p.name, p.ty, p.span, place, function);
        self.t.locals[l].pass = Some(p.pass);
        self.t.locals[l].is_shared = p.is_shared;
        self.t.locals[l].is_precise = p.decl.is_some_and(|d| ast.has(d, Word::Precise));
        if self.notes() {
            self.note_declared(l);
        }
    }
    pub(crate) fn step(&mut self, s: Step) -> StepId {
        self.w.meter.work(1);
        self.t.step_locs.push(self.statement);
        self.t.steps.push(s)
    }
    pub(crate) fn sequence(&mut self, steps: &[StepId]) -> StepId {
        // A deferred statement needs the block, because its end is when it runs.
        if let &[one] = steps
            && !matches!(self.t.steps[one], Step::Defer(_))
        {
            return one;
        }
        let r = self.t.step_refs.extend(steps.iter().copied());
        self.step(Step::Block(r))
    }
    pub(crate) fn nothing(&mut self) -> StepId {
        self.step(Step::Block(slag_base::Range::EMPTY))
    }

    pub(crate) fn stmt(&mut self, s: StmtId) -> Res<StepId> {
        let start = self.ast.stmt_spans[s].start;
        let around = core::mem::replace(&mut self.statement, start);
        self.w.depth += 1;
        let r = self.stmt_at(s, &[], Name::NONE);
        self.w.depth -= 1;
        self.statement = around;
        r
    }
    /// Checks statements that stand after each other, in a scope of their own.
    pub(crate) fn scoped_items(&mut self, items: slag_base::Range<ItemId>) -> Res<StepId> {
        let names = self.names.len();
        let items = List::from(self.ast.items(items));
        self.block_start = names;
        for &i in &items {
            self.declare_ahead(i)?;
        }
        let mut out = List::new();
        for i in items {
            self.block_start = names;
            if self.changes_function(i, names)? {
                continue;
            }
            out.push(self.stmt(i)?);
        }
        self.names.truncate(names);
        Ok(self.sequence(&out))
    }
    /// Checks a statement in a scope of its own.
    pub(crate) fn scoped(&mut self, s: StmtId) -> Res<StepId> {
        let names = self.names.len();
        self.block_start = names;
        let r = self.stmt(s)?;
        self.names.truncate(names);
        Ok(self.sequence(&[r]))
    }
    fn stmt_at(&mut self, s: StmtId, mods: &[Modifier], label: Name) -> Res<StepId> {
        let span = self.ast.stmt_spans[s];
        match self.ast.stmts[s] {
            Stmt::Error | Stmt::Empty => Ok(self.nothing()),
            Stmt::Block(items) => self.scoped_items(items),
            Stmt::Expr(e) => {
                let n = self.value(e)?;
                let n = self.settled(n)?;
                if !self.is_error(n) {
                    self.unused_comparison(e);
                }
                self.check_dropped(n);
                let n = self.marked_statement(mods, n);
                Ok(self.step(Step::Expr(n)))
            }
            Stmt::Decl(decls) => {
                let starts_loop = core::mem::take(&mut self.starts_loop);
                let mut out = List::new();
                let all = List::from(self.ast.members(decls));
                let is_alone = all.len() == 1;
                for d in all {
                    // In HLSL every variable of a loop hides those before it, even one of the same statement.
                    if starts_loop && self.is_hlsl() {
                        self.block_start = self.names.len();
                    }
                    if let Some(s) = self.local_decl(d, is_alone)? {
                        if !is_alone {
                            self.t.grouped.insert(s);
                        }
                        out.push(s);
                    }
                }
                Ok(self.sequence(&out))
            }
            Stmt::If { cond, yes, no } => {
                let names = self.names.len();
                let cond = self.condition(cond)?;
                let around = self.cx;
                if let Some(promise) = self.shown_by(cond)? {
                    self.cx = self.w.when_kept(around, promise);
                }
                let yes = self.scoped(yes);
                self.cx = around;
                let yes = yes?;
                // HLSL lets the `else` see the variable of the condition.
                if !self.is_hlsl() {
                    self.names.truncate(names);
                }
                let no = match no {
                    Some(n) => Some(self.scoped(n)?),
                    None => None,
                };
                self.names.truncate(names);
                let hint = self.hint(mods);
                Ok(self.step(Step::If {
                    cond,
                    yes,
                    no,
                    hint,
                }))
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
            } => {
                let names = self.names.len();
                self.block_start = names;
                self.starts_loop = true;
                let header = (init, cond, step);
                let init = match init {
                    Some(i) => Some(self.stmt(i)?),
                    None => None,
                };
                self.starts_loop = false;
                let counted = self.repetitions(header.0, header.1, header.2, span)?;
                let cond = match cond {
                    Some(c) => Some(self.condition(c)?),
                    None => None,
                };
                self.wants_commas = true;
                let step = match step {
                    Some(e) => Some(self.value(e)?),
                    None => None,
                };
                self.wants_commas = false;
                if let Some(n) = step {
                    self.check_dropped(n);
                }
                let id = self.push_jump(label, true, false);
                let body = self.scoped(body)?;
                self.jumps.pop();
                // In HLSL the variable of a loop stays until the end of the block, and hides one from before the loop.
                if !self.is_hlsl() {
                    self.names.truncate(names);
                }
                let (times, promise) = self.most_repetitions(mods)?;
                let counted = counted.map(|(n, by)| Counted {
                    times: n,
                    by,
                    spare: self.spare_repetitions(mods, times, n),
                });
                let l = self.step(Step::Loop {
                    id,
                    cond,
                    step,
                    body,
                    after: false,
                    hint: self.hint(mods) | promise,
                    times,
                    counted,
                });
                Ok(match init {
                    Some(i) => self.sequence(&[i, l]),
                    None => l,
                })
            }
            Stmt::While { cond, body } => {
                let names = self.names.len();
                let cond = self.condition(cond)?;
                let id = self.push_jump(label, true, false);
                let body = self.scoped(body)?;
                self.jumps.pop();
                self.names.truncate(names);
                let (times, promise) = self.most_repetitions(mods)?;
                let hint = self.hint(mods) | promise;
                Ok(self.step(Step::Loop {
                    id,
                    cond: Some(cond),
                    step: None,
                    body,
                    after: false,
                    counted: None,
                    hint,
                    times,
                }))
            }
            Stmt::DoWhile { body, cond } => {
                let id = self.push_jump(label, true, false);
                let body = self.scoped(body)?;
                self.jumps.pop();
                let cond = self.condition(cond)?;
                let (times, promise) = self.most_repetitions(mods)?;
                let hint = self.hint(mods) | promise;
                Ok(self.step(Step::Loop {
                    id,
                    cond: Some(cond),
                    step: None,
                    body,
                    after: true,
                    counted: None,
                    hint,
                    times,
                }))
            }
            Stmt::Switch { value, cases } => self.switch(value, cases, label, self.hint(mods)),
            Stmt::Break(name) => self.leave(name, false, span),
            Stmt::Continue => self.leave(Name::NONE, true, span),
            Stmt::Return(e) => self.return_(e, span),
            Stmt::Discard => Ok(self.step(Step::Discard)),
            Stmt::Defer(body) => {
                let before: List<bool> = self.jumps.iter().map(|j| j.blocked).collect();
                for j in self.jumps.iter_mut() {
                    j.blocked = true;
                }
                let in_defer = core::mem::replace(&mut self.in_defer, true);
                let body = self.scoped(body)?;
                self.in_defer = in_defer;
                for (j, b) in self.jumps.iter_mut().zip(before) {
                    j.blocked = b;
                }
                Ok(self.step(Step::Defer(body)))
            }
            Stmt::Label { name, body } => {
                let mut inner = body;
                while let Stmt::Attributed { body, .. } = self.ast.stmts[inner] {
                    inner = body;
                }
                // Only a loop or `switch` can be left. Elsewhere the label is kept to tell that from one that nobody wrote.
                if matches!(
                    self.ast.stmts[inner],
                    Stmt::For { .. }
                        | Stmt::While { .. }
                        | Stmt::DoWhile { .. }
                        | Stmt::Switch { .. }
                ) {
                    return self.stmt_at(body, mods, name);
                }
                self.push_jump(name, false, false);
                let step = self.scoped(body)?;
                self.jumps.pop();
                Ok(step)
            }
            Stmt::Attributed { mods: m, body } => {
                let own = List::from(self.ast.mods.slice(m));
                self.check_attributes(&own, body)?;
                let mut all = List::from(mods);
                all.extend_from_slice(self.ast.mods.slice(m));
                self.statement = self.ast.stmt_spans[body].start;
                self.stmt_at(body, &all, label)
            }
            Stmt::CompileTimeFor {
                name,
                first,
                last,
                body,
            } => self.repeat(name, first, last, body, span),
            Stmt::Throw(e) => self.throw(e, span),
            Stmt::Catch {
                body,
                param,
                handler,
            } => self.catch(body, param, handler),
            Stmt::TargetSwitch(cases) => self.choice(cases, false, span),
            Stmt::StageSwitch(cases) => self.choice(cases, true, span),
            Stmt::ForIn { .. } => {
                // An older version does not have it, and that has been reported.
                if self.w.units[self.unit].options.version >= 2027 {
                    self.unsupported(
                        span,
                        "a loop over a sequence",
                        "count with an index in a 'for' loop",
                    );
                }
                Ok(self.nothing())
            }
            Stmt::GpuForeach { .. } => {
                self.unsupported(
                    span,
                    "'__GPU_FOREACH'",
                    "write a compute shader, and start it from the host",
                );
                Ok(self.nothing())
            }
            Stmt::IntrinsicAsm(args) => self.native_text(args, span),
            Stmt::RequireCapability(names) => self.demand(names, span),
        }
    }
    fn unused_comparison(&mut self, e: ExprId) {
        if let Expr::Binary {
            op: BinaryOp::Eq, ..
        } = self.ast.exprs[e]
        {
            let span = self.ast.expr_spans[e];
            self.report(
                Diag::warning(30058, span, "the result of '==' is not used")
                    .help("'=' changes the value of a variable"),
            );
        }
    }
    fn condition(&mut self, e: ExprId) -> Res<NodeId> {
        if let Expr::Assign { op: None, .. } = self.ast.exprs[e] {
            let span = self.ast.expr_spans[e];
            self.report(
                Diag::error(30057, span, "this condition changes a variable")
                    .help("write '==' to compare, or put the assignment into parentheses"),
            );
            return Ok(self.error_node(span));
        }
        let n = self.value_for(e, TermId::BOOL)?;
        let n = self.convert(n, TermId::BOOL, Site::Implicit)?;
        self.decided(n)
    }
    /// A variable that a condition declares. `if (let x = maybe)` tests whether there is a value and gives it to `x`, and HLSL's `if (int n = count())` tests the variable.
    pub(crate) fn let_condition(&mut self, d: DeclId, span: Span) -> Res<NodeId> {
        let decl = self.ast.decls[d];
        if decl.kind == DeclKind::Var {
            return self.tested_variable(d, span);
        }
        let Some(init) = decl.init else {
            return Ok(self.error_node(span));
        };
        let v = self.value(init)?;
        let opt = self.ty(v);
        let inner = match self.w.terms.get(opt) {
            Term::Ref { sym, args } if sym == self.w.known.optional && !sym.is_none() => {
                self.w.terms.list(args)[0]
            }
            _ => {
                if !self.is_error(v) {
                    let t = self.show(opt);
                    self.error(
                        30019,
                        self.span(v),
                        text!("'let' in a condition needs an 'Optional', but this is '{t}'"),
                    );
                }
                return Ok(self.error_node(span));
            }
        };
        let l = self.declare_local(decl.name, inner, decl.name_span, Place::Fixed, None);
        let n = self.node(NodeKind::Let(l, v), TermId::BOOL, span);
        // Upstream reads the value where the condition ends.
        let end = Span::at(self.ast.expr_spans[init].end, 1);
        if self.w.sources.text(end) == ")" {
            self.t.nodes[n].at = end.start;
        }
        Ok(n)
    }
    fn tested_variable(&mut self, d: DeclId, span: Span) -> Res<NodeId> {
        self.block_start = self.names.len();
        let decl = self.ast.decls[d];
        let step = self.local_decl(d, true)?;
        let read = self.name(decl.name, decl.name_span)?;
        let Some(Step::Var { local, init }) = step.map(|s| self.t.steps[s]) else {
            // A `static` variable got its value before the program started.
            return Ok(read);
        };
        let Some(init) = init else {
            return Ok(self.error_node(span));
        };
        let test = self.convert(read, TermId::BOOL, Site::Implicit)?;
        Ok(self.node(NodeKind::Bind(local, init, test), TermId::BOOL, span))
    }
    fn is_hlsl(&self) -> bool {
        self.w.units[self.unit].options.hlsl
    }
    /// What attributes tell the compiler of the target about a jump.
    fn hint(&self, mods: &[Modifier]) -> u16 {
        let a = &self.w.attrs;
        let known = [
            (a.branch, flags::BRANCH),
            (a.flatten, flags::FLATTEN),
            (a.unroll, flags::UNROLL),
            (a.force_unroll, flags::UNROLL | flags::FORCE_UNROLL),
            (a.loop_, flags::KEEP_LOOP),
        ];
        let attributes = mods.iter().filter(|m| m.kind == ModKind::Attribute);
        attributes
            .filter_map(|m| known.iter().find(|k| k.0 == m.name))
            .fold(0, |all, k| all | k.1)
    }
    /// How often a loop runs at most, as its attributes say, and [`flags::COUNTED`] when `[ForceUnroll]` is the one that says it.
    fn most_repetitions(&mut self, mods: &[Modifier]) -> Res<(Option<TermId>, u16)> {
        let a = &self.w.attrs;
        // The first is a promise about the output, and a loop cannot run more often than that.
        let names = [a.force_unroll, a.max_iters, a.unroll];
        let int = TermId::scalar(Scalar::I32);
        for name in names {
            let found = mods
                .iter()
                .find(|m| m.kind == ModKind::Attribute && m.name == name);
            let Some(&e) = found.and_then(|m| self.ast.args(m.args).first()) else {
                continue;
            };
            if name == names[2] {
                // HLSL has this one, and there it is only a wish.
                return Ok((self.try_constant(e, int)?, 0));
            }
            let n = self.constant(e, int)?;
            if name == names[1] {
                return Ok((Some(n), 0));
            }
            // Zero stands for no number.
            if self.w.terms.as_int(n) != Some(0) {
                return Ok((Some(n), flags::COUNTED));
            }
        }
        Ok((None, 0))
    }
    /// The `[MaxIters]` of a loop that runs less often than it says.
    fn spare_repetitions(
        &self,
        mods: &[Modifier],
        said: Option<TermId>,
        n: TermId,
    ) -> Option<Span> {
        let name = self.w.attrs.max_iters;
        let m = mods
            .iter()
            .find(|m| m.kind == ModKind::Attribute && m.name == name)?;
        let said = self.w.terms.as_int(said?)?;
        (self.w.terms.as_int(n)? < said).then(|| self.w.mark_span(m))
    }
    pub(crate) fn push_jump(&mut self, label: Name, is_loop: bool, is_switch: bool) -> JumpId {
        let id = JumpId(self.t.jumps);
        self.t.jumps += 1;
        self.jumps.push(Jump {
            id,
            label,
            is_loop,
            is_switch,
            blocked: false,
            catches: Catches::Nothing,
        });
        id
    }
    fn leave(&mut self, label: Name, again: bool, span: Span) -> Res<StepId> {
        let target = self
            .jumps
            .iter()
            .rev()
            .find(|j| match label {
                Name::NONE => j.is_loop || j.is_switch && !again,
                l => j.label == l,
            })
            .copied();
        let word = if again { "continue" } else { "break" };
        let Some(j) = target else {
            if label.is_none() {
                let (code, what) = if again {
                    (30004, "a loop")
                } else {
                    (30003, "a loop or 'switch'")
                };
                self.error(code, span, text!("'{word}' is only allowed inside {what}"));
            } else {
                let l = text!("{}", self.w.name(label));
                self.error(
                    30053,
                    span,
                    text!("no statement around this '{word}' has the label '{l}'"),
                );
            }
            return Ok(self.nothing());
        };
        if !j.is_loop && !j.is_switch {
            let l = text!("{}", self.w.name(label));
            let what = text!("'{l}' is no loop or 'switch', so 'break' cannot leave it");
            let help = "put the label before the loop, or put the statements into a function and use 'return'";
            self.report(Diag::error(30054, span, what).help(help));
            return Ok(self.nothing());
        }
        if j.blocked {
            let code = if again { 30109 } else { 30108 };
            self.error(code, span, text!("'{word}' cannot leave a 'defer'"));
            return Ok(self.nothing());
        }
        Ok(self.step(if again {
            Step::Continue(j.id)
        } else {
            Step::Break(j.id)
        }))
    }
    fn return_(&mut self, e: Option<ExprId>, span: Span) -> Res<StepId> {
        if self.in_defer {
            self.error(30110, span, "'return' cannot leave a 'defer'");
            return Ok(self.nothing());
        }
        if !self.lambdas.is_empty() {
            return self.return_from_lambda(e, span);
        }
        let result = self.result;
        let value = match e {
            Some(e) => {
                let mut n = self.passed(e)?;
                if self.w.kind(self.scope) == Kind::Ctor && self.ty(n) != TermId::VOID {
                    // A constructor that returns a value makes it the new object.
                    let place = self.this_node(span)?;
                    let ty = self.ty(place);
                    let value = self.convert(n, ty, Site::Implicit)?;
                    n = self.node(NodeKind::Assign { place, value }, TermId::VOID, span);
                }
                if result == TermId::VOID && self.ty(n) == TermId::VOID {
                    // Such as `return f();` in a function without a result.
                    let s = self.step(Step::Expr(n));
                    let r = self.step(Step::Return(None));
                    return Ok(self.sequence(&[s, r]));
                }
                let n = self.convert(n, result, Site::Implicit)?;
                if self.w.kind(self.scope) == Kind::RefGet {
                    self.check_returned_place(n);
                }
                Some(n)
            }
            None => {
                if result != TermId::VOID && !result.is_error() {
                    let t = self.show(result);
                    self.error(
                        30006,
                        span,
                        text!("this 'return' needs a value of type '{t}'"),
                    );
                }
                None
            }
        };
        Ok(self.step(Step::Return(value)))
    }
    fn switch(
        &mut self,
        value: ExprId,
        cases: slag_base::Range<slag_syntax::CaseId>,
        label: Name,
        hint: u16,
    ) -> Res<StepId> {
        let v = self.value(value)?;
        let mut v = self.decided(v)?;
        let mut ty = self.ty(v);
        if ty == TermId::BOOL {
            v = self.convert(v, TermId::scalar(Scalar::I32), Site::Implicit)?;
            ty = self.ty(v);
        }
        let countable = self.is_int(ty) || self.w.is_enum(ty).is_some();
        if !countable && !self.is_error(v) {
            let t = self.show(ty);
            self.error(
                30607,
                self.span(v),
                text!("'switch' needs an integer or an enum, but this is '{t}'"),
            );
            v = self.error_node(self.span(v));
            ty = TermId::ERROR;
        }
        // The instruction takes integers.
        let mut stored = ty;
        if let Some(e) = self.w.is_enum(ty)
            && self.w.tag_type(e)? == TermId::BOOL
        {
            stored = TermId::scalar(Scalar::I32);
            v = self.cast_node(v, stored);
        }
        let id = self.push_jump(label, false, true);
        let mut seen: List<(TermId, Span)> = List::new();
        let mut default: Option<Span> = None;
        let mut out: List<Case> = List::new();
        let names = self.names.len();
        // The cases share one scope.
        for c in cases.iter() {
            for i in List::from(self.ast.items(self.ast.cases[c].body)) {
                self.declare_ahead(i)?;
            }
        }
        for c in cases.iter() {
            let c = self.ast.cases[c];
            let marks = List::from(self.ast.mods.slice(c.mods));
            self.check_marks(&marks, 0, false, "a 'case'")?;
            let mut values = List::new();
            for e in List::from(self.ast.args(c.values)) {
                let n = self.value(e)?;
                if ty.is_error() {
                    continue;
                }
                let k = self.constant_of(n, ty)?;
                if k.is_error() {
                    continue;
                }
                if self.w.terms.as_int(k).is_none() {
                    self.not_known_here(39999, e, k, "the value of a 'case'");
                    continue;
                }
                let at = self.ast.expr_spans[e];
                if let Some(&(_, first)) = seen.iter().find(|(t, _)| *t == k) {
                    self.report(
                        Diag::error(
                            30605,
                            c.span,
                            "this 'case' has a value that another one has",
                        )
                        .label(first, "the first 'case' with this value"),
                    );
                    continue;
                }
                seen.push((k, at));
                let k = self.w.terms.calc(Calc::Cast, stored, &[k]);
                values.push(self.constant_node(k, stored, at));
            }
            if c.default {
                if let Some(first) = default {
                    self.report(
                        Diag::error(30602, c.span, "a 'switch' has at most one 'default'")
                            .label(first, "the first 'default'"),
                    );
                    continue;
                }
                default = Some(c.span);
            }
            let mut body = List::new();
            for i in List::from(self.ast.items(c.body)) {
                self.block_start = names;
                body.push(self.stmt(i)?);
            }
            let body = self.sequence(&body);
            let values = self.refs(&values);
            out.push(Case {
                values,
                default: c.default,
                body,
            });
        }
        self.names.truncate(names);
        self.jumps.pop();
        let cases = self.t.cases.extend(out);
        Ok(self.step(Step::Switch {
            id,
            value: v,
            cases,
            hint,
        }))
    }
    /// `$for`, which repeats its body while compiling.
    fn repeat(
        &mut self,
        name: Name,
        first: Option<ExprId>,
        last: ExprId,
        body: StmtId,
        span: Span,
    ) -> Res<StepId> {
        let int = TermId::scalar(Scalar::I32);
        let first = match first {
            Some(e) => self.constant(e, int)?,
            None => self.w.terms.int(0),
        };
        let last = self.constant(last, int)?;
        let (Some(a), Some(b)) = (self.w.terms.as_int(first), self.w.terms.as_int(last)) else {
            if !first.is_error() && !last.is_error() {
                self.unsupported(
                    span,
                    "'$for' with a range that depends on generic arguments or other modules",
                    "use a 'for' loop",
                );
            }
            return Ok(self.nothing());
        };
        if b.saturating_sub(a) > MAX_REPEATED {
            self.unsupported(
                span,
                "'$for' with this many repetitions",
                "use a 'for' loop",
            );
            return Ok(self.nothing());
        }
        let mut out = List::new();
        for i in a..b {
            let names = self.names.len();
            let v = self.w.terms.int(i);
            self.declare_local(name, int, span, Place::Fixed, Some(v));
            out.push(self.scoped(body)?);
            self.names.truncate(names);
        }
        Ok(self.sequence(&out))
    }

    // Declarations inside a body.

    /// Types can be used in the whole block, also before their declaration.
    fn declare_ahead(&mut self, s: StmtId) -> Res<()> {
        let Stmt::Decl(decls) = self.ast.stmts[s] else {
            return Ok(());
        };
        for d in List::from(self.ast.members(decls)) {
            if self.is_type_decl(d) && !self.belongs_to_value(d)? {
                self.declare_inside(d)?;
            }
        }
        Ok(())
    }
    /// Whether a declaration names a type that is a member of a local variable, as in `typealias T = value.Item`.
    /// Such a type exists only from the declaration on.
    fn belongs_to_value(&mut self, d: DeclId) -> Res<bool> {
        let decl = self.ast.decls[d];
        let Some(mut e) = decl.ty.filter(|_| decl.kind == DeclKind::TypeAlias) else {
            return Ok(false);
        };
        let mut is_member = false;
        while let Expr::Member { base, .. } = self.ast.exprs[e] {
            is_member = true;
            e = base;
        }
        let Expr::Name(name) = self.ast.exprs[e] else {
            return Ok(false);
        };
        if !is_member {
            return Ok(false);
        }
        let entry = self.names.iter().rev().find(|(n, _)| *n == name);
        Ok(match entry {
            Some((_, e)) => matches!(e, Entry::Local(_)),
            None => {
                let found = self.lookup(name, self.ast.expr_spans[e])?;
                found.is_err_and(|c| c.is_empty())
            }
        })
    }
    fn is_type_decl(&self, d: DeclId) -> bool {
        matches!(
            self.ast.decls[d].kind,
            DeclKind::Struct
                | DeclKind::Class
                | DeclKind::Enum
                | DeclKind::Interface
                | DeclKind::TypeAlias
        )
    }

    /// `is_alone` says that the statement declares nothing else.
    fn local_decl(&mut self, d: DeclId, is_alone: bool) -> Res<Option<StepId>> {
        let decl = self.ast.decls[d];
        let is_var = matches!(decl.kind, DeclKind::Var | DeclKind::Let);
        if is_var && !self.ast.has(d, Word::Static) {
            return self.local_var(d);
        }
        if decl.kind == DeclKind::Error {
            return Ok(None);
        }
        if self.is_type_decl(d) {
            if self.belongs_to_value(d)?
                && let Some(e) = decl.ty
            {
                let twice = self.conflict(d);
                let t = self.type_expr(e)?;
                self.names.push((decl.name, Entry::Type(t, decl.name_span)));
                self.names.extend(twice);
            } else if let Some(s) = self.sym_inside(d) {
                // It was declared at the start of the block, before the variables between them.
                self.keep_around(s);
            }
            return Ok(None);
        }
        let s = self.declare_inside(d)?;
        if let (true, Some(s)) = (is_var, s) {
            let ty = self.w.type_of(s)?;
            if !ty.is_error()
                && let Some(start) = self.start_inside(s)?
            {
                return Ok(Some(start));
            }
            if self.w.starts_early(s)? {
                self.t.unused.push(Unused::Start { var: s, is_alone });
            }
            // The value of a constant takes the place of its name, so nothing else looks at how it is written.
            if !self.quiet {
                self.w.check_value_of(s, ListId::EMPTY)?;
            }
        }
        Ok(None)
    }
    fn declare_inside(&mut self, d: DeclId) -> Res<Option<Sym>> {
        let decl = self.ast.decls[d];
        let twice = self.conflict(d);
        let Some(s) = self.sym_inside(d) else {
            return Ok(None);
        };
        self.keep_around(s);
        self.check_open_block(d, Some(s));
        self.names.push((decl.name, Entry::Sym(s)));
        self.names.extend(twice);
        if decl.kind == DeclKind::Enum && self.w.is_unscoped(s) {
            for c in List::from(self.w.children_of(s)) {
                if self.w.kind(c) == Kind::Case {
                    self.names.push((self.w.syms[c].name, Entry::Sym(c)));
                }
            }
        }
        Ok(Some(s))
    }
    /// Everything in a body that is no variable is a declaration like outside, only that its name ends with the block.
    ///
    /// A check that starts again has to find the same symbols, because it waits for an answer about one of them.
    fn sym_inside(&mut self, d: DeclId) -> Option<Sym> {
        let unit = self.unit_inside();
        let key = (self.scope, unit, d);
        if let Some(&s) = self.w.syms_inside.get(&key) {
            self.declared.insert(s);
            return Some(s);
        }
        let ast = self.ast.clone();
        let s = self.w.declare(unit, &ast, d, self.scope)?;
        self.declared.insert(s);
        self.w.syms[s].flags |= flag::LOCAL;
        self.w.syms_inside.insert(key, s);
        let block = self.block_inside(s);
        self.w.blocks_inside.insert(s, block);
        Some(s)
    }
    /// The open block, to which a new declaration belongs, and the one around it.
    fn block_inside(&self, s: Sym) -> (Sym, Sym) {
        let start = self.block_start.min(self.names.len());
        let last = |names: &[(Name, Entry)]| {
            names.iter().rev().find_map(|&(_, e)| match e {
                Entry::Sym(s) => self.w.blocks_inside.get(&s).copied(),
                _ => None,
            })
        };
        match last(&self.names[start..]) {
            Some(block) => block,
            None => (s, last(&self.names[..start]).map_or(Sym::NONE, |b| b.0)),
        }
    }
    /// The unit whose tree has the code that is being checked.
    ///
    /// What the code declares has to be in this one, because the number of a declaration counts those of its tree.
    pub(crate) fn unit_inside(&mut self) -> UnitId {
        let Some(body) = self.body else {
            return self.unit;
        };
        if let Some(&unit) = self.w.inside.get(&body) {
            return unit;
        }
        let outer = self.w.units[self.unit].clone();
        let unit = self.w.units.push(Unit {
            ast: self.ast.clone(),
            ..outer
        });
        self.w.inside.insert(body, unit);
        unit
    }
    /// Checks everything that the code has declared so far.
    pub(crate) fn check_declared(&mut self) -> Res<()> {
        let declared = core::mem::take(&mut self.declared);
        // Nobody would hear of it, and whoever asks for the messages checks the code again.
        if self.quiet {
            return Ok(());
        }
        self.w.check_with_members(&declared)
    }
    /// Warns about a member of a `cbuffer` in this body when the block around it has declared the name before, or the other way round.
    ///
    /// Such a member is visible in the whole block, so the same name means two things there.
    fn check_open_block(&mut self, d: DeclId, s: Option<Sym>) {
        let start = self.block_start.min(self.names.len());
        let before = List::from(&self.names[start..]);
        let (name, span) = (self.ast.decls[d].name, self.ast.decls[d].name_span);
        let is_open = |s: Sym| self.w.kind(s) == Kind::Block && self.w.is_open_block(s);
        let members = |s: Sym| {
            let all = self.w.children_of(s).iter().map(|&m| &self.w.syms[m]);
            all.map(|m| (m.name, m.span))
        };
        let mut found: List<(Name, Span, Span)> = List::new();
        if let Some(s) = s.filter(|&s| is_open(s)) {
            for (name, at) in members(s) {
                let old = before.iter().rev().find(|(n, _)| *n == name);
                let old = old.and_then(|(_, e)| self.place_of(*e));
                found.extend(old.map(|old| (name, at, old)));
            }
        }
        for (_, e) in before.iter() {
            if let Entry::Sym(b) = *e
                && is_open(b)
            {
                let same = members(b).filter(|m| m.0 == name);
                found.extend(same.map(|(name, old)| (name, span, old)));
            }
        }
        for (name, at, old) in found {
            let shown = text!("{}", self.w.name(name));
            let d = conflict(&shown, at, Repeat::Warning);
            self.report(d.note(old, was_declared(&shown)));
        }
    }
    /// Where something is declared that has one meaning.
    fn place_of(&self, e: Entry) -> Option<Span> {
        match e {
            Entry::Local(l) => Some(self.t.locals[l].span),
            Entry::Type(_, at) | Entry::Twice(Some([_, at])) => Some(at),
            Entry::Sym(s) if self.w.kind(s) != Kind::Func => Some(self.w.syms[s].span),
            Entry::Twice(None) | Entry::Sym(_) => None,
        }
    }
    /// Reports a second declaration of a name in the same block. What it returns stands for the name afterwards.
    fn conflict(&mut self, d: DeclId) -> Option<(Name, Entry)> {
        let decl = self.ast.decls[d];
        let (name, span) = (decl.name, decl.name_span);
        let old = self.names[self.block_start.min(self.names.len())..]
            .iter()
            .rev()
            .find(|(n, _)| *n == name)
            .map(|&(_, e)| e);
        let old = old?;
        if let Entry::Twice(None) = old {
            return Some((name, old));
        }
        let at = self.place_of(old)?;
        let (how, places) = match decl.kind {
            DeclKind::Var | DeclKind::Let if infers_type(&self.ast, d) => {
                (Repeat::Warning, Some([at, span]))
            }
            _ => (Repeat::Error, None),
        };
        let shown = text!("{}", self.w.name(name));
        let d = conflict(&shown, span, how);
        self.report(match at == span {
            true => d.read_again(&self.w.sources),
            false => d.note(at, was_declared(&shown)),
        });
        Some((name, Entry::Twice(places)))
    }
    fn local_var(&mut self, d: DeclId) -> Res<Option<StepId>> {
        let decl = self.ast.decls[d];
        let ast = self.ast.clone();
        let plain = self.w.check_plain_modifiers(self.unit, &ast, d);
        for c in plain? {
            self.check_computed(d, c)?;
        }
        self.w.refuse_bits(&ast, d);
        let written = decl.ty.filter(|&e| ast.exprs[e] != Expr::InferredType);
        let mut ty = match written {
            Some(e) => {
                let t = self.value_type(e)?;
                self.w.check_matrix_words(self.cx, &ast, d, t);
                let t = self.w.with_modifiers(t, &ast, d);
                let t = self.w.not_void(t, ast.expr_spans[e]);
                let t = self.w.no_pack(self.cx, t, ast.expr_spans[e]);
                self.w.is_endless(t)?;
                let (at, token) = (ast.expr_spans[e], ast.expr_tokens[e]);
                match self.w.check_optional(t, at, token)? {
                    true => t,
                    false => TermId::ERROR,
                }
            }
            None => TermId::ERROR,
        };
        let mut init = None;
        if let Some(e) = decl.init {
            let n = match written {
                Some(_) => self.value_for(e, ty)?,
                None => self.value(e)?,
            };
            self.check_readable(n);
            if written.is_none() {
                ty = self.natural_type(n)?;
            } else if self.w.is_unsized_array(ty) {
                ty = self.complete_array(ty, e)?;
            }
            init = Some(self.convert(n, ty, Site::Implicit)?);
        } else if written.is_none() {
            let name = text!("{}", self.w.name(decl.name));
            self.error(
                30620,
                decl.name_span,
                text!("'{name}' needs a type or an initial value"),
            );
        } else {
            init = self.implicit_value(ty, decl.name_span)?;
        }
        self.w.check_mesh_words(&ast, d, ty);
        self.w.is_endless(ty)?;
        let v = Variable {
            name: self.w.name(decl.name).into(),
            at: decl.name_span,
            ty,
            is_given: false,
            is_inferred: written.is_none(),
        };
        let is_static = ast.has(d, Word::Static);
        self.w.check_local(&v, is_static, decl.init.is_some())?;
        let twice = self.conflict(d);
        self.check_open_block(d, None);
        let constant = ast.has(d, Word::Const) || ast.has(d, Word::ConstExpr);
        let place = if constant || decl.kind == DeclKind::Let {
            Place::Fixed
        } else {
            Place::Var
        };
        let countable =
            ty.as_scalar().is_some_and(|s| !s.is_float()) || self.w.is_enum(ty).is_some();
        let value = match init {
            Some(n) if constant && countable && !self.is_error(n) => self.fold(n)?,
            Some(n) if self.w.is_function(ty) => Some(self.given_function(n)),
            _ => None,
        };
        if let (Some(n), Some(v)) = (init, value)
            && self.w.has_no_value(v)
        {
            self.report_disputed(n)?;
        }
        if self.notes() {
            let is_let = decl.kind == DeclKind::Let;
            self.note_form(decl.name_span, is_let, written.is_none());
        }
        let local = self.declare_local(decl.name, ty, decl.name_span, place, value);
        self.t.locals[local].init = init.filter(|_| constant);
        self.names.extend(twice);
        self.t.locals[local].is_precise = ast.has(d, Word::Precise);
        Ok(Some(self.step(Step::Var { local, init })))
    }
}
