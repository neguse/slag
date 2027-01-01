//! Checks expressions: finds what names mean and gives every part a type.
//!
//! The same code reads types, because a type is an expression whose result is a type.

use crate::diff::Derived;
use crate::fold::Answers;
use crate::meaning::Wanted;
use crate::modifiers::written_number;
use crate::near::distance;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Loc, Map, Name, Range, Set, Severity, Shared, Span, Text, text};
use slag_ir::{Calc, ListId, Op, Scalar, Swizzle, Sym, Term, TermId};
use slag_syntax::{
    Ast, BinaryOp, DeclKind, Expr, ExprId, FloatSuffix, ModId, ModKind, Special, Via,
};

/// What a name declared inside a body means.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Entry {
    Local(LocalId),
    Sym(Sym),
    /// Another name, declared at this place, for a type that belongs to a local variable.
    Type(TermId, Span),
    /// One block declares it twice, at these places. `None` when that is an error, which has been reported.
    Twice(Option<[Span; 2]>),
}

/// A statement that `break` or `continue` can name.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Jump {
    pub id: JumpId,
    pub label: Name,
    pub is_loop: bool,
    pub is_switch: bool,
    /// The jump would leave a `defer`.
    pub blocked: bool,
    /// Which errors go there.
    pub catches: Catches,
}

/// Which errors a handler takes.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Catches {
    Nothing,
    Type(TermId),
    Everything,
}

/// Checks the expressions and statements of one declaration.
pub struct Fx<'w> {
    pub w: &'w mut World,
    pub(crate) unit: UnitId,
    pub(crate) ast: Shared<Ast>,
    /// The declaration that contains the code. Names are looked up from here outwards.
    pub(crate) scope: Sym,
    /// The generic parameters that the code may use.
    pub(crate) cx: GenericsId,
    pub(crate) t: Tree,
    pub(crate) names: List<(Name, Entry)>,
    /// The type whose members can be used without `this`, and what may be done with `this`.
    /// For a function outside of a type that still has `this` it is that function.
    pub(crate) this: Option<(Sym, Place)>,
    /// The result type of the function around the code.
    pub(crate) result: TermId,
    /// The type of the errors that may leave the function around the code. `void` when it does not throw.
    pub(crate) throws: TermId,
    /// Calls that can throw and to which no `try` belongs so far, with the types of their errors.
    pub(crate) uncovered: List<(NodeId, TermId)>,
    pub(crate) jumps: List<Jump>,
    /// Set while candidates are only tried. Nothing is reported then.
    pub(crate) quiet: bool,
    /// The expression that is being checked, and the token that stands for it.
    pub(crate) current: (Span, Loc),
    /// Where the statement starts that is being checked.
    pub(crate) statement: Loc,
    /// Where the names of the innermost block start in `names`.
    pub(crate) block_start: usize,
    pub(crate) in_defer: bool,
    /// The variable that `__return_val` means, once something has used it.
    pub(crate) own_result: Option<LocalId>,
    /// The next declaration is that of a `for`.
    pub(crate) starts_loop: bool,
    /// `new` stands in front of the type that is constructed next.
    pub(crate) makes_object: bool,
    pub(crate) known_parts: Map<(crate::init::Asked, TermId), bool>,
    /// The packs that each `expand` around has used so far, as they are written outside of it.
    pub(crate) expansions: List<List<TermId>>,
    pub(crate) answers: Answers,
    /// The code around each lambda whose body is being checked, from the outside inwards.
    pub(crate) lambdas: List<crate::lambda::Around>,
    /// How often each lambda has been checked.
    pub(crate) lambda_counts: Map<slag_syntax::DeclId, u32>,
    /// The function whose body this is, and [`World::reading`].
    /// Only a body has a tree of its own, and all other code stands in the tree of its unit.
    pub(crate) body: Option<(Sym, u32)>,
    /// What the code declares besides its variables.
    pub(crate) declared: Set<Sym>,
    /// The code belongs to a function that is marked as differentiable.
    pub(crate) differentiable: bool,
    /// Derivatives are made from this body, so it must not write to parts of shared variables.
    pub(crate) guards_shared: bool,
    /// Names are looked up without asking whether they may be used here.
    pub(crate) sees_all: bool,
    /// A declaration that its own name does not mean here, but something further out.
    itself: Option<Sym>,
    /// This code runs, so that a type alone is not enough for the names in it.
    pub(crate) needs_values: bool,
    /// Only the type of this code is asked for. A size that it calculates may count the variable that gets the type.
    pub(crate) wants_type: bool,
    /// A comma is usual here, as in the step of a `for`. Anywhere else it may be a mistake.
    pub(crate) wants_commas: bool,
    /// For how many wrong names the right ones have been searched.
    pub(crate) searches: u32,
    /// The names that nothing declares and for which no message has said yet what to do, with the numbers of the messages.
    pub(crate) undeclared: List<(NodeId, Name, usize)>,
}

impl<'w> Fx<'w> {
    /// For the types and values inside a declaration.
    pub fn for_decl(w: &'w mut World, s: Sym) -> Res<Fx<'w>> {
        let cx = w.generics(s)?;
        let d = w.syms[s];
        // A variable that takes its type from its value cannot be a part of that value.
        let takes_type = w.takes_type_from_value(s);
        let is_beside = takes_type || matches!(d.kind, Kind::Alias | Kind::Property);
        // What stands after the colon of a type is outside of that type. Only its generic parameters can be used there.
        let scope = if d.kind == Kind::Base { d.parent } else { s };
        let ast = w.units[d.unit].ast.clone();
        Ok(Fx {
            w,
            unit: d.unit,
            ast,
            scope,
            cx,
            t: Tree::default(),
            names: List::new(),
            this: None,
            result: TermId::VOID,
            throws: TermId::VOID,
            uncovered: List::new(),
            jumps: List::new(),
            quiet: false,
            statement: Loc::NONE,
            current: (Span::NONE, Loc::NONE),
            block_start: 0,
            in_defer: false,
            own_result: None,
            starts_loop: false,
            makes_object: false,
            known_parts: Map::new(),
            expansions: List::new(),
            answers: Answers::default(),
            lambdas: List::new(),
            lambda_counts: Map::new(),
            body: None,
            declared: Set::new(),
            differentiable: false,
            guards_shared: false,
            sees_all: false,
            itself: is_beside.then_some(s),
            needs_values: false,
            wants_type: false,
            wants_commas: false,
            searches: 0,
            undeclared: List::new(),
        })
    }
    /// For the type of a declaration, as in `struct S { Light Light; }`, where the first name does not mean the member.
    pub(crate) fn beside(self) -> Fx<'w> {
        let itself = Some(self.scope);
        Fx { itself, ..self }
    }
    /// For names in a scope that is not a declaration with types, such as a module.
    pub(crate) fn for_scope(w: &'w mut World, unit: UnitId, scope: Sym) -> Fx<'w> {
        let ast = w.units[unit].ast.clone();
        Fx {
            unit,
            ast,
            scope,
            ..Fx::for_types(w, GenericsId(0))
        }
    }
    /// For questions about types that come from no source.
    pub(crate) fn for_types(w: &'w mut World, cx: GenericsId) -> Fx<'w> {
        Fx {
            w,
            unit: UnitId(0),
            ast: Shared::default(),
            scope: Sym::NONE,
            cx,
            t: Tree::default(),
            names: List::new(),
            this: None,
            result: TermId::VOID,
            throws: TermId::VOID,
            uncovered: List::new(),
            jumps: List::new(),
            quiet: true,
            statement: Loc::NONE,
            current: (Span::NONE, Loc::NONE),
            block_start: 0,
            in_defer: false,
            own_result: None,
            starts_loop: false,
            makes_object: false,
            known_parts: Map::new(),
            expansions: List::new(),
            answers: Answers::default(),
            lambdas: List::new(),
            lambda_counts: Map::new(),
            body: None,
            declared: Set::new(),
            differentiable: false,
            guards_shared: false,
            sees_all: false,
            itself: None,
            needs_values: false,
            wants_type: false,
            wants_commas: false,
            searches: 0,
            undeclared: List::new(),
        }
    }

    // Nodes.

    pub(crate) fn node(&mut self, kind: NodeKind, ty: TermId, span: Span) -> NodeId {
        self.placed(kind, ty, span, Place::Value)
    }
    pub(crate) fn placed(
        &mut self,
        kind: NodeKind,
        ty: TermId,
        span: Span,
        place: Place,
    ) -> NodeId {
        self.w.meter.work(1);
        let at = match self.current {
            (whole, token) if whole == span => token,
            _ => span.start,
        };
        self.t.nodes.push(Node {
            at,
            kind,
            ty,
            span,
            place,
            literal: false,
            from_one: false,
            hidden: false,
            named: false,
        })
    }
    pub(crate) fn error_node(&mut self, span: Span) -> NodeId {
        self.node(NodeKind::Error, TermId::ERROR, span)
    }
    pub(crate) fn constant_node(&mut self, value: TermId, ty: TermId, span: Span) -> NodeId {
        self.node(NodeKind::Const(value), ty, span)
    }
    /// A constant that has been calculated from another one.
    pub(crate) fn constant_from(
        &mut self,
        n: NodeId,
        value: TermId,
        ty: TermId,
        span: Span,
    ) -> NodeId {
        let named = self.t.nodes[n].named;
        let c = self.constant_node(value, ty, span);
        self.t.nodes[c].named = named;
        c
    }
    pub(crate) fn refs(&mut self, nodes: &[NodeId]) -> Range<RefId> {
        self.t.refs.extend(nodes.iter().copied())
    }
    pub(crate) fn ty(&self, n: NodeId) -> TermId {
        self.t.nodes[n].ty
    }
    pub(crate) fn span(&self, n: NodeId) -> Span {
        self.t.nodes[n].span
    }
    pub(crate) fn is_error(&self, n: NodeId) -> bool {
        self.t.nodes[n].kind == NodeKind::Error || self.t.nodes[n].ty == TermId::ERROR
    }

    // Messages.

    pub(crate) fn report(&mut self, mut d: Diag) {
        if self.quiet {
            return;
        }
        if d.token.is_none() {
            let token = self.token_of(d.span());
            d.token = (token != d.span()).then_some(token);
        }
        self.w.diags.push(d);
    }
    /// Where the token starts that stands for an expression. This is quick for the one that is being checked.
    pub(crate) fn start_in(&self, span: Span) -> Loc {
        match self.current {
            (whole, token) if whole == span => token,
            _ => self.token_of(span).start,
        }
    }
    /// The token that stands for an expression, a statement or something else at a place.
    pub(crate) fn token_of(&self, span: Span) -> Span {
        let spans = &self.ast.expr_spans;
        // Of several with the same extent, the last one is outside of the others.
        match spans.ids().rev().find(|&e| spans[e] == span) {
            Some(e) => self.ast.expr_tokens[e],
            None => self.w.sources.first_word(span),
        }
    }
    pub(crate) fn error(&mut self, code: u32, span: Span, message: impl Into<Text>) {
        self.report(Diag::error(code, span, message));
    }
    pub(crate) fn unsupported(
        &mut self,
        span: Span,
        what: impl core::fmt::Display,
        help: &str,
    ) -> NodeId {
        self.report(Diag::unsupported(span, what, help));
        self.error_node(span)
    }
    pub(crate) fn show(&self, t: TermId) -> Text {
        if let Some(text) = self.lambda_type(t) {
            return text;
        }
        self.w.show_in(t, Some(&self.w.generics_table[self.cx]))
    }
    /// Shows two types of one message. What is around their declarations is added when they would look alike without it.
    pub(crate) fn show_two(&self, a: TermId, b: TermId) -> (Text, Text) {
        let (x, y) = (self.show(a), self.show(b));
        if x != y || a == b {
            return (x, y);
        }
        (self.w.show_full(self.cx, a), self.w.show_full(self.cx, b))
    }
    /// Describes a node for a message that expected something else.
    pub(crate) fn describe(&self, n: NodeId) -> Text {
        match self.t.nodes[n].kind {
            NodeKind::Type(t) => text!("the type '{}'", self.show(t)),
            NodeKind::Scope(s) => text!("the namespace '{}'", self.w.sym_name(s)),
            NodeKind::Overload(s) => match self.t.cands(s).first() {
                Some(c) => {
                    let name = self.w.sym_name(c.sym);
                    match self.w.kind(c.sym) {
                        kind if kind.is_type() => text!("the generic type '{name}'"),
                        _ => text!("the function '{name}'"),
                    }
                }
                None => Text::from("a function"),
            },
            NodeKind::Unclear(_) => Text::from("a name with several meanings"),
            NodeKind::List(_) => Text::from("an initializer list"),
            _ => text!("a value of type '{}'", self.show(self.ty(n))),
        }
    }

    // Names.

    /// The position of a generic parameter among those that the declaration sees.
    fn generic_param(&mut self, s: Sym, name: Name) -> Res<Option<u32>> {
        if !self.w.has(s, flag::HAS_GENERICS) || self.w.kind(s) == Kind::Base {
            return Ok(None);
        }
        let ast = self.w.ast_of(s);
        let decl = ast.decls[self.w.syms[s].decl];
        let at = ast
            .members(decl.generics)
            .iter()
            .position(|&p| ast.decls[p].name == name);
        let Some(at) = at else { return Ok(None) };
        let g = self.w.generics(s)?;
        Ok(Some(self.w.generics_table[g].outer + at as u32))
    }
    /// A generic parameter as an expression.
    pub(crate) fn param_node(&mut self, i: u32, span: Span) -> NodeId {
        let p = self.w.generics_table[self.cx].params[i as usize];
        let term = self.w.terms.param(i);
        match p.kind {
            ParamKind::Value => self.constant_node(term, p.ty, span),
            ParamKind::ValuePack => {
                let ty = self.w.terms.expand(p.ty, term);
                self.constant_node(term, ty, span)
            }
            _ => self.node(NodeKind::Type(term), TermId::TYPE, span),
        }
    }
    /// The declarations that a name can mean outside of the body, from the inside outwards.
    ///
    /// The search ends at the first scope where the name has one meaning that is no function.
    /// As long as there are functions, or several meanings, scopes further out can add some.
    pub(crate) fn lookup(&mut self, name: Name, span: Span) -> Res<Result<NodeId, List<Cand>>> {
        let mut out: List<Cand> = List::new();
        let mut distance = 0;
        let mut s = self.scope;
        let mut inner = Sym::NONE;
        while !s.is_none() {
            if let Some(i) = self.generic_param(s, name)? {
                if out.is_empty() {
                    return Ok(Ok(self.param_node(i, span)));
                }
                break;
            }
            let kind = self.w.kind(s);
            let before = out.len();
            if kind.has_members() && s != self.scope {
                let ty = self.w.this_type(s)?;
                let is_own = self.this.is_some_and(|(owner, _)| owner == s);
                // A lambda that asks for `this` takes it with it, and then it can no longer stand for a function.
                let is_asked = is_own
                    && (self.lambdas.is_empty() || !self.members(ty, None, name)?.is_empty());
                let this = match is_asked {
                    true => Some(self.this_node(span)?),
                    false => None,
                };
                let found = self.members(ty, this, name)?;
                out.extend(found);
            } else if !matches!(kind, Kind::Base) {
                let outer = {
                    let n = self.w.inner_generics(s)?;
                    let n = self.w.generics_table[n].params.len() as u32;
                    self.w.terms.identity(n)
                };
                self.named(s, name, outer, &mut out)?;
                self.keep_open(inner, before, &mut out);
                if before == 0 {
                    let inside = out.iter().map(|c| c.sym);
                    let inside = inside.filter(|s| self.w.blocks_inside.contains_key(s));
                    let nearest = inside.map(|s| self.w.syms[s].span);
                    let nearest = nearest.max_by_key(|at| at.start);
                    if let Some(n) = self.seen_around(inner, name, nearest, span) {
                        return Ok(Ok(n));
                    }
                }
            }
            for c in out[before..].iter_mut() {
                c.distance = distance;
            }
            if self.is_settled(&out) {
                break;
            }
            inner = s;
            s = self.w.syms[s].parent;
            distance += 1;
        }
        // The core library lies around every module.
        if !self.is_settled(&out) {
            let start = out.len();
            self.named_in_library(name, &mut out);
            for c in out[start..].iter_mut() {
                c.distance = distance;
            }
        }
        self.keep_nearest(&mut out);
        Ok(Err(out))
    }
    /// Whether a name means anything outside of the body.
    fn is_declared(&mut self, name: Name, span: Span) -> Res<bool> {
        Ok(match self.lookup(name, span)? {
            Ok(_) => true,
            Err(cands) => !cands.is_empty(),
        })
    }
    /// Leaves out what a body declares in blocks that do not contain `inner`, a declaration of the same body.
    ///
    /// Without such a declaration the body itself asks, which has looked through its open blocks already.
    fn keep_open(&self, inner: Sym, first: usize, out: &mut List<Cand>) {
        let block_of = |s: Sym| self.w.blocks_inside.get(&s).copied();
        let mut open: List<Sym> = List::new();
        let mut at = block_of(inner);
        while let Some((block, around)) = at {
            open.push(block);
            let found = out[first..]
                .iter()
                .find(|c| block_of(c.sym).is_some_and(|b| b.0 == block));
            // What a block declares hides the names further out, except that all functions with one name are meant.
            if found.is_some_and(|c| self.w.kind(c.sym) != Kind::Func) {
                break;
            }
            at = block_of(around);
        }
        let mut place = 0;
        out.retain(|c| {
            place += 1;
            place <= first || block_of(c.sym).is_none_or(|b| open.contains(&b.0))
        });
    }
    /// What a namespace, module or function declares under a name, with what `using` and `import` add.
    pub(crate) fn named(
        &mut self,
        s: Sym,
        name: Name,
        outer: ListId,
        out: &mut List<Cand>,
    ) -> Res<()> {
        let itself = self.itself;
        let mut add = |sym: Sym| {
            if !out.iter().any(|c| c.sym == sym) && Some(sym) != itself {
                out.push(Cand {
                    sym,
                    outer,
                    proof: None,
                    this: None,
                    given: Range::EMPTY,
                    free: false,
                    distance: 0,
                });
            }
        };
        for &c in self.w.declared(s, name) {
            add(c);
        }
        for ns in self.w.opened_through(s)? {
            for &c in self.w.declared(ns, name) {
                add(c);
            }
        }
        for other in self.w.continued(s) {
            for &c in self.w.declared(other, name) {
                add(c);
            }
        }
        Ok(())
    }
    pub(crate) fn named_in_library(&mut self, name: Name, out: &mut List<Cand>) {
        for m in self.w.libraries(self.w.units[self.unit].module) {
            for &sym in self.w.declared(self.w.modules[m].root, name) {
                out.push(Cand {
                    sym,
                    outer: ListId::EMPTY,
                    proof: None,
                    this: None,
                    given: Range::EMPTY,
                    free: false,
                    distance: 0,
                });
            }
        }
    }
    /// The members of a type with this name. `this` is the value before the dot.
    ///
    /// What is no function hides everything in types and interfaces further away.
    /// Interfaces that know nothing of each other are equally near, so that a type parameter can have two members with one name.
    pub(crate) fn members(
        &mut self,
        ty: TermId,
        this: Option<NodeId>,
        name: Name,
    ) -> Res<List<Cand>> {
        let facets = self.w.facets(self.cx, ty)?;
        let head = self.w.head(ty);
        let is_interface = head.is_some_and(|(s, _)| self.w.kind(s) == Kind::Interface);
        let mut out: List<Cand> = List::new();
        for f in facets.iter() {
            if self.w.named_in(f.scope, name).is_empty() {
                continue;
            }
            // An interface has no answers for what it asks for, and neither for what it inherits.
            // With its claim as a proof, there would seem to be some.
            let (outer, proof) = match self.w.terms.get(f.term) {
                Term::Ref { args, .. } if is_interface && f.proof.is_some() => (args, None),
                _ => (f.args, f.proof),
            };
            // A constructor of the base makes only a part of the value.
            if f.up > 0 && f.proof.is_none() && name == self.w.attrs.ctor {
                continue;
            }
            let (start, is_asked) = (out.len(), self.w.kind(f.scope) == Kind::Interface);
            let is_near = start == 0 || is_asked && self.is_unrelated(&out, f.scope)?;
            let this = match this {
                Some(n) if f.up > 0 => Some(self.upcast(n, f.up)?),
                t => t,
            };
            let free = self.w.kind(f.scope) == Kind::Extension && {
                let t = self.w.type_of(f.scope)?;
                matches!(self.w.terms.get(t), Term::Param(_))
            };
            for s in List::from(self.w.named_in(f.scope, name)) {
                let k = self.w.kind(s);
                if matches!(k, Kind::Base | Kind::Other) || Some(s) == self.itself {
                    continue;
                }
                let cand = Cand {
                    sym: s,
                    outer,
                    proof,
                    this,
                    given: Range::EMPTY,
                    free,
                    distance: 0,
                };
                if is_near || k.is_overloadable() {
                    out.push(cand);
                }
            }
            let mut found = out[start..].iter().map(|c| self.w.kind(c.sym));
            if !is_asked && found.any(|k| !k.is_overloadable()) {
                break;
            }
        }
        Ok(out)
    }
    /// The part of a value that belongs to the struct `up` steps further up.
    pub(crate) fn upcast(&mut self, n: NodeId, up: u32) -> Res<NodeId> {
        let mut n = n;
        for _ in 0..up {
            let facets = self.w.facets(self.cx, self.ty(n))?;
            let Some(base) = facets
                .iter()
                .find(|f| f.up == 1 && f.proof.is_none())
                .map(|f| f.term)
            else {
                return Ok(n);
            };
            let (span, place) = (self.span(n), self.t.nodes[n].place);
            n = self.placed(NodeKind::Super(n), base, span, place);
        }
        Ok(n)
    }
    /// The type that `this.name` means where there is no `this`, as in a static function. It has all members that belong to no value, and any other is reported.
    fn type_of_this(&mut self, name: Name, span: Span) -> Res<Option<NodeId>> {
        let Some(owner) = self.w.owner(self.scope).filter(|_| self.this.is_none()) else {
            return Ok(None);
        };
        let ty = self.w.this_type(owner)?;
        let found = self.members(ty, None, name)?;
        if found.is_empty() {
            return Ok(None);
        }
        if found.iter().any(|c| self.w.has(c.sym, flag::STATIC)) {
            return Ok(Some(self.node(NodeKind::Type(ty), TermId::TYPE, span)));
        }
        let name = text!("{}", self.w.name(name));
        let d = Diag::error(
            30120,
            span,
            text!("'{name}' belongs to a value, but there is no 'this' here"),
        );
        let help = match self.w.has(self.scope, flag::STATIC) {
            true => text!(
                "remove 'static' from the function, or give it the value whose '{name}' it needs"
            ),
            false => text!("only what is 'static' can be used here"),
        };
        self.report(d.token(self.token_of(span)).help(help));
        Ok(Some(self.error_node(span)))
    }
    pub(crate) fn this_node(&mut self, span: Span) -> Res<NodeId> {
        match self.this {
            Some((owner, _)) if !self.lambdas.is_empty() => {
                let ty = self.w.this_type(owner)?;
                self.take_this(ty, span)
            }
            Some((owner, place)) => {
                let ty = if self.w.kind(owner) == Kind::Func {
                    let sig = self.w.sig(owner)?;
                    self.w.sig_table[sig].this_type
                } else {
                    self.w.this_type(owner)?
                };
                Ok(self.placed(NodeKind::This, ty, span, place))
            }
            None => {
                self.error(
                    38101,
                    span,
                    "there is no 'this' here, because this code does not belong to a value",
                );
                Ok(self.error_node(span))
            }
        }
    }

    pub(crate) fn name(&mut self, name: Name, span: Span) -> Res<NodeId> {
        self.name_as(name, span, Wanted::Any)
    }
    fn name_as(&mut self, name: Name, span: Span, wanted: Wanted) -> Res<NodeId> {
        let local = self.names.iter().rposition(|&(n, _)| n == name);
        if self.notes() {
            self.offer_names(span)?;
            if let Some(at) = local {
                self.note_variable(at, span);
            }
        }
        match local.map(|at| self.names[at].1) {
            Some(Entry::Local(_)) => return self.variable(local.unwrap_or(0), span),
            Some(Entry::Twice(places)) => {
                if let Some(places) = places {
                    self.report_twice(name, places, span);
                }
                return Ok(self.error_node(span));
            }
            Some(Entry::Type(t, _)) => return Ok(self.node(NodeKind::Type(t), TermId::TYPE, span)),
            Some(Entry::Sym(sym)) => {
                let n = self.w.generics_table[self.cx].params.len() as u32;
                let outer = self.w.terms.identity(n);
                return self.entity(
                    List::from([Cand {
                        sym,
                        outer,
                        proof: None,
                        this: None,
                        given: Range::EMPTY,
                        free: false,
                        distance: 0,
                    }]),
                    span,
                );
            }
            None => {}
        }
        match self.lookup(name, span)? {
            Ok(n) => {
                if self.notes() {
                    self.note_param(n, span);
                }
                Ok(n)
            }
            // That there is no value to which a member could belong is not what is wrong with a type.
            Err(cands)
                if matches!(wanted, Wanted::Type | Wanted::Generic)
                    && self.is_member_without_value(&cands) =>
            {
                let (name, at) = (self.w.name(name), self.w.syms[cands[0].sym].span);
                let (number, needed) = match wanted {
                    Wanted::Type => (30060, "a type is needed here"),
                    _ => (39999, "generic arguments need a generic declaration"),
                };
                let what = text!("{needed}, but '{name}' is a member");
                let note = text!("'{name}' is declared here");
                self.report(Diag::error(number, span, what).note(at, note));
                Ok(self.error_node(span))
            }
            Err(cands) if !cands.is_empty() => self.entity(cands, span),
            Err(_) => self.undefined(name, span, wanted),
        }
    }
    fn is_member_without_value(&self, cands: &[Cand]) -> bool {
        let is_member = |c: &Cand| matches!(self.w.kind(c.sym), Kind::Field | Kind::Bits);
        matches!(cands, [c] if c.this.is_none() && is_member(c))
    }
    pub(crate) fn local_node(&mut self, l: LocalId, span: Span) -> NodeId {
        let v = self.t.locals[l];
        if let Some(value) = v.value {
            // Nothing is known about a function that is chosen at run time.
            if self.w.is_function(v.ty) {
                let kind = match value {
                    TermId::VOID => NodeKind::Local(l),
                    f => NodeKind::Func(f),
                };
                return self.placed(kind, v.ty, span, v.place);
            }
            return self.constant_node(value, v.ty, span);
        }
        self.placed(NodeKind::Local(l), v.ty, span, v.place)
    }
    /// Leaves out what may not be used here, and says so when nothing is left.
    pub(crate) fn visible(&mut self, cands: List<Cand>, span: Span) -> Res<List<Cand>> {
        let mut out = List::new();
        for &c in cands.iter() {
            if self.w.is_visible(c.sym, self.scope, self.unit)? {
                out.push(c);
            }
        }
        if let (true, Some(&c)) = (out.is_empty(), cands.first()) {
            match self.w.is_promised(c.sym, self.scope, self.unit)? {
                true => out.push(c),
                false => self.not_visible(c.sym, self.token_of(span)),
            }
        }
        Ok(out)
    }
    pub(crate) fn not_visible(&mut self, s: Sym, used: Span) {
        let name = match self.w.kind(s) {
            Kind::Ctor => text!(
                "a constructor of '{}'",
                self.w.path_of(self.w.syms[s].parent)
            ),
            Kind::Subscript => text!(
                "the subscript of '{}'",
                self.w.path_of(self.w.syms[s].parent)
            ),
            _ => text!("'{}'", self.w.sym_name(s)),
        };
        let word = self.w.access_of(s).text();
        let at = self.w.syms[s].span;
        self.report(
            Diag::error(
                30600,
                used,
                text!("{name} cannot be used here, because it is {word}"),
            )
            .note(at, text!("{name} is declared here")),
        );
    }
    /// The type in a call of its constructor. An implicit conversion names none.
    fn called_at(&self, call: Span) -> Span {
        let spans = &self.ast.expr_spans;
        let callee = spans.ids().rev().find_map(|e| match self.ast.exprs[e] {
            Expr::Call { func, .. } if spans[e] == call => Some(func),
            _ => None,
        });
        callee.map_or(call, |e| spans[e])
    }
    /// Warns about a declaration that its author does not want to be used any more.
    pub(crate) fn check_use(&mut self, s: Sym, span: Span) {
        if self.quiet || self.w.units[self.unit].options.library {
            return;
        }
        let d = self.w.syms[s];
        let is_library = self.w.has(s, flag::LIBRARY);
        let ast = &self.w.units[d.unit].ast;
        let text = |e: Option<&ExprId>| match e.map(|&e| ast.exprs[e]) {
            Some(Expr::Str(n)) => text!("{}", self.w.name(n)),
            _ => Text::new(),
        };
        let name = match d.kind {
            Kind::Ctor => Text::from("this constructor"),
            _ => text!("'{}'", self.w.sym_name(s)),
        };
        let removed = ast.attr(d.decl, self.w.attrs.removed).and_then(|m| {
            let args = ast.args(m.args);
            match args.first().map(|&e| ast.exprs[e]) {
                Some(_) => {
                    let n = written_number(ast, args[0])?;
                    let is_past = i64::from(self.ast.version) >= n;
                    is_past.then(|| (n, text(args.get(1))))
                }
                _ => None,
            }
        });
        let deprecated = ast.attr(d.decl, self.w.attrs.deprecated);
        if removed.is_none() && deprecated.is_none() {
            return;
        }
        let span = match d.kind {
            Kind::Ctor => self.called_at(span),
            _ => span,
        };
        let found = match (removed, deprecated) {
            (Some((n, why)), _) => {
                let since = match n < 0 {
                    true => Text::new(),
                    false => text!(" since language version {n}"),
                };
                let what = text!("{name} does not exist any more{since}: {why}");
                Diag::error(31207, span, what)
            }
            (None, Some(m)) => Diag::warning(
                31200,
                span,
                text!("{name} is deprecated: {}", text(ast.args(m.args).first())),
            ),
            (None, None) => return,
        };
        self.report(match is_library {
            true => found,
            false => found.note(d.span, text!("{name} is declared here")),
        });
    }
    /// Turns what a name can mean into an expression.
    pub(crate) fn entity(&mut self, cands: List<Cand>, span: Span) -> Res<NodeId> {
        if cands.is_empty() {
            return Ok(self.error_node(span));
        }
        let mut cands = match self.sees_all {
            true => cands,
            false => self.visible(cands, span)?,
        };
        if let Some(n) = self.unclear(&mut cands, span) {
            if self.notes() {
                self.note_decl(&cands, span)?;
            }
            return Ok(n);
        }
        for c in cands.iter_mut().filter(|c| c.this.is_none()) {
            c.this = self.value_around(c.sym, span)?;
        }
        let Some(&c) = cands.first() else {
            return Ok(self.error_node(span));
        };
        if self.notes() {
            self.note_decl(&cands, span)?;
        }
        let kind = self.w.kind(c.sym);
        let generic = matches!(
            kind,
            Kind::Struct | Kind::Class | Kind::Interface | Kind::Alias | Kind::Assoc
        ) && self.has_own_params(c.sym)?;
        if generic || matches!(kind, Kind::Func | Kind::Ctor | Kind::Subscript) {
            let range = self.t.cands.extend(cands);
            let set = self.t.sets.push(range);
            return Ok(self.node(NodeKind::Overload(set), TermId::OVERLOAD, span));
        }
        self.check_use(c.sym, span);
        if kind.is_type() {
            let t = self.type_ref(c, c.outer)?;
            return Ok(self.node(NodeKind::Type(t), TermId::TYPE, span));
        }
        match kind {
            Kind::Module | Kind::Namespace if cands.len() == 1 => {
                Ok(self.node(NodeKind::Scope(c.sym), TermId::VOID, span))
            }
            Kind::Module | Kind::Namespace => {
                let range = self.t.cands.extend(cands);
                let set = self.t.sets.push(range);
                Ok(self.node(NodeKind::Overload(set), TermId::OVERLOAD, span))
            }
            Kind::Case => {
                let ty = self.w.type_of(c.sym)?;
                let value = self.w.value_of(c.sym)?.unwrap_or(TermId::ERROR);
                Ok(self.constant_node(value, ty, span))
            }
            Kind::Global => {
                let ty = self.w.type_of(c.sym)?;
                let ty = self.w.fill(ty, c.outer)?;
                self.t.unused.extend(c.this.map(Unused::Value));
                if let Some(witness) = c.proof {
                    let t = self.w.terms.add(Term::Proj {
                        witness,
                        req: c.sym,
                        args: ListId::EMPTY,
                    });
                    let t = self.w.norm(t)?;
                    // Only values that are known while checking are more than the address of a variable.
                    if self.w.is_countable(ty) {
                        return Ok(self.constant_node(t, ty, span));
                    }
                    return Ok(self.placed(NodeKind::Global(t), ty, span, Place::Fixed));
                }
                let value = match self.w.is_recursive(c.sym, c.outer)? {
                    true => None,
                    false => self.w.value_of(c.sym)?,
                };
                if let Some(v) = value {
                    if !self.w.has(c.sym, flag::LIBRARY) {
                        let t = self.w.terms.add(Term::Ref {
                            sym: c.sym,
                            args: c.outer,
                        });
                        self.t.unused.push(Unused::Constant(t, span));
                    }
                    let v = self.w.fill(v, c.outer)?;
                    // Without arguments the declaration has the message.
                    if !self.quiet && c.outer != ListId::EMPTY && self.w.has_no_value(v) {
                        self.w.check_value_of(c.sym, c.outer)?;
                    }
                    let n = self.constant_node(v, ty, span);
                    self.t.nodes[n].named = true;
                    return Ok(n);
                }
                let changes = self.w.has(c.sym, flag::STATIC) && !self.w.is_constant(c.sym)
                    || self.w.has(c.sym, flag::SHARED)
                    || self.w.is_given(c.sym)
                    || self.w.is_mutable_parameter(c.sym)?;
                let t = self.w.terms.add(Term::Ref {
                    sym: c.sym,
                    args: c.outer,
                });
                // The program gives it a number, so everything that takes a generic argument can use it.
                if self.w.terms.is_decided_later(c.sym)
                    && self.w.is_constant(c.sym)
                    && self.w.is_countable(ty)
                {
                    return Ok(self.constant_node(t, ty, span));
                }
                if let Some(value) = self.counter(c.sym, ty, span)? {
                    return Ok(value);
                }
                let place = if changes { Place::Var } else { Place::Fixed };
                if let Some(buffer) = self.w.pushed_buffer(c.sym)? {
                    let g = self.placed(NodeKind::Global(t), buffer, span, Place::Fixed);
                    return Ok(self.placed(NodeKind::Deref(g), ty, span, place));
                }
                Ok(self.placed(NodeKind::Global(t), ty, span, place))
            }
            // An older compiler of HLSL gives the numbers and not the buffer, so that all of them can be assigned at once.
            Kind::Block if self.w.has_block_name(c.sym) && self.w.is_copied_block(c.sym) => {
                self.content_of_block(c.sym, span)
            }
            Kind::Block => self.block(c.sym, span),
            Kind::Field | Kind::Bits => match c.this {
                Some(base) => self.field(base, c.sym, c.outer, span),
                None => {
                    let name = text!("{}", self.w.sym_name(c.sym));
                    self.error(
                        30100,
                        span,
                        text!("'{name}' belongs to a value, but there is no value here"),
                    );
                    Ok(self.error_node(span))
                }
            },
            Kind::Property => {
                let member = self.member_ref(c, c.outer)?;
                let ty = self.w.sig(c.sym)?;
                let ty = self.w.sig_table[ty].result;
                let ty = self.w.fill(ty, c.outer)?;
                let mut args = List::new();
                // Outside of types a property belongs to nothing.
                if !self.w.has(c.sym, flag::STATIC) && self.w.owner(c.sym).is_some() {
                    match c.this {
                        Some(n) => args.push(n),
                        None => return self.this_node(span),
                    }
                }
                let place = self.place_of_access(c.sym, args.first().copied());
                let args = self.refs(&args);
                Ok(self.placed(NodeKind::Access { member, args }, ty, span, place))
            }
            // Inside of an accessor its name hides functions outside of it.
            _ if kind.is_accessor() => Ok(self.unsupported(
                span,
                "calling an accessor by its own name",
                "write a function for what both do, and call that",
            )),
            _ => {
                self.report_unbound(c.sym);
                Ok(self.error_node(span))
            }
        }
    }
    /// Says that nothing gives a global parameter such as `type_param T` its meaning.
    fn report_unbound(&mut self, s: Sym) {
        let decl = self.w.decl(s);
        let word = match decl.kind {
            DeclKind::GlobalTypeParam => "type",
            DeclKind::GlobalValueParam => "value",
            _ => return,
        };
        let name = text!("{}", self.w.sym_name(s));
        let what =
            text!("nothing says which {word} '{name}' stands for, so shader code cannot use it");
        // It does not name the use, so that all uses together give one message.
        let d = Diag::error(38207, decl.name_span, what);
        let help = match word {
            "type" => text!(
                "make the function that uses it generic, or define the type with 'typealias {name} = ...;'"
            ),
            _ => text!(
                "make the function that uses it generic, or define a constant 'static const ... {name} = ...;'"
            ),
        };
        self.report(d.help(help));
    }
    /// The value that something in a block without a variable belongs to when only its name is written.
    fn value_around(&mut self, s: Sym, span: Span) -> Res<Option<NodeId>> {
        let block = self.w.syms[s].parent;
        let belongs = matches!(
            self.w.kind(s),
            Kind::Field | Kind::Bits | Kind::Func | Kind::Property
        );
        if !belongs || self.w.has(s, flag::STATIC) || !self.w.is_open_block(block) {
            return Ok(None);
        }
        self.content_of_block(block, span).map(Some)
    }
    /// What is in a block, which a shader may be able to change.
    fn content_of_block(&mut self, block: Sym, span: Span) -> Res<NodeId> {
        let g = self.block(block, span)?;
        let content = self.opened(g, span).unwrap_or(g);
        if self.w.is_mutable_parameter(block)? {
            self.t.nodes[content].place = Place::Var;
        }
        Ok(content)
    }
    pub(crate) fn field(
        &mut self,
        base: NodeId,
        field: Sym,
        outer: ListId,
        span: Span,
    ) -> Res<NodeId> {
        let ty = self.w.type_of(field)?;
        let ty = self.w.fill(ty, outer)?;
        // An object can always be changed, whatever may be done with the reference to it.
        let place = match self.w.is_class(self.ty(base)) {
            true => Place::Var,
            false => self.t.nodes[base].place,
        };
        let place = if self.w.has(field, flag::CONST) && place == Place::Var {
            Place::Fixed
        } else {
            place
        };
        Ok(self.placed(NodeKind::Field { base, field }, ty, span, place))
    }
    pub(crate) fn has_own_params(&mut self, s: Sym) -> Res<bool> {
        if !self.w.has(s, flag::HAS_GENERICS) {
            return Ok(false);
        }
        let g = self.w.generics(s)?;
        Ok(self.w.generics_table[g].own > 0)
    }
    /// Whether some generic parameter has no argument yet. The length of an array that the program leaves out is one, too.
    ///
    /// Until then the types of the function mean nothing outside of it.
    pub(crate) fn is_unsolved(&mut self, c: Cand) -> Res<bool> {
        let g = self.w.generics(c.sym)?;
        Ok(self.w.generics_table[g].params.len() > self.w.terms.list(c.outer).len())
    }
    /// The term for a declaration that was found, with all of its arguments.
    /// A member of an interface stays a question to the proof until the type is known.
    pub(crate) fn member_ref(&mut self, c: Cand, args: ListId) -> Res<TermId> {
        let t = match c.proof {
            Some(witness) => {
                let n = self.w.terms.list(c.outer).len();
                let own = List::from(&self.w.terms.list(args)[n..]);
                let args = self.w.terms.add_list(&own);
                Term::Proj {
                    witness,
                    req: c.sym,
                    args,
                }
            }
            None => Term::Ref { sym: c.sym, args },
        };
        let t = self.w.terms.add(t);
        self.w.norm(t)
    }
    /// The type that a type declaration stands for with these arguments.
    pub(crate) fn type_ref(&mut self, c: Cand, args: ListId) -> Res<TermId> {
        if let Some(&t) = self.w.builtin.get(&c.sym) {
            return Ok(t);
        }
        match self.w.kind(c.sym) {
            Kind::Alias => {
                let t = self.w.type_of(c.sym)?;
                let t = self.w.fill(t, args)?;
                self.w.keep_promises(self.cx, t)
            }
            _ => self.member_ref(c, args),
        }
    }

    // Types.

    /// The type that an expression names. An interface stays an interface.
    pub fn type_expr(&mut self, e: ExprId) -> Res<TermId> {
        let n = self.expr_as(e, Wanted::Type)?;
        self.as_type(n)
    }
    /// The type that an expression names, as the type of a value.
    pub fn value_type(&mut self, e: ExprId) -> Res<TermId> {
        let t = self.type_expr(e)?;
        Ok(self.w.as_value_type(t))
    }
    pub(crate) fn as_type(&mut self, n: NodeId) -> Res<TermId> {
        let node = self.t.nodes[n];
        match node.kind {
            NodeKind::Error => Ok(TermId::ERROR),
            NodeKind::Type(t) => Ok(t),
            NodeKind::Overload(set) => {
                let c = self.t.cands(set)[0];
                if self.w.kind(c.sym).is_type() {
                    return self.apply_type(c, None, node.span);
                }
                self.not_a_type(n);
                Ok(TermId::ERROR)
            }
            _ => {
                self.not_a_type(n);
                Ok(TermId::ERROR)
            }
        }
    }
    fn not_a_type(&mut self, n: NodeId) {
        let what = self.describe(n);
        let what = text!("a type is needed here, but this is {what}");
        let d = Diag::error(30060, self.span(n), what);
        let d = self.with_place(n, d);
        self.report(d);
    }
    /// Shows the declaration of what an expression names, because the name can also be that of something further out.
    fn with_place(&self, n: NodeId, d: Diag) -> Diag {
        let named = match self.t.nodes[n].kind {
            NodeKind::Local(l) => {
                let l = &self.t.locals[l];
                return d.note(l.span, text!("'{}' is declared here", self.w.name(l.name)));
            }
            NodeKind::Field { field, .. } => Some(field),
            NodeKind::Global(t) => match self.w.terms.get(t) {
                Term::Ref { sym, .. } => Some(sym),
                _ => None,
            },
            NodeKind::Overload(set) => self.t.cands(set).first().map(|c| c.sym),
            _ => None,
        };
        match named.filter(|&s| !self.w.has(s, flag::LIBRARY)) {
            Some(s) => {
                let name = self.w.sym_name(s);
                d.note(self.w.syms[s].span, text!("'{name}' is declared here"))
            }
            None => d,
        }
    }
    /// A type or a constant, for places that take both.
    pub fn term_expr(&mut self, e: ExprId) -> Res<TermId> {
        let n = self.expr(e)?;
        self.as_term(n)
    }
    fn as_term(&mut self, n: NodeId) -> Res<TermId> {
        match self.t.nodes[n].kind {
            NodeKind::Type(t) => Ok(self.w.as_value_type(t)),
            NodeKind::Overload(_) | NodeKind::Error => {
                let t = self.as_type(n)?;
                Ok(self.w.as_value_type(t))
            }
            _ => match self.fold(n)? {
                Some(v) => self.w.norm(v),
                None => {
                    self.not_constant(n)?;
                    Ok(TermId::ERROR)
                }
            },
        }
    }
    /// The value of an expression that has to be known while compiling.
    pub fn constant(&mut self, e: ExprId, ty: TermId) -> Res<TermId> {
        let n = self.value(e)?;
        self.constant_of(n, ty)
    }
    pub(crate) fn constant_of(&mut self, n: NodeId, ty: TermId) -> Res<TermId> {
        let v = self.late_constant_of(n, ty)?;
        if self.w.terms.is_specialized(v) {
            self.not_constant(n)?;
            return Ok(TermId::ERROR);
        }
        Ok(v)
    }
    /// The same for a place where the value can depend on specialization constants.
    fn late_constant_of(&mut self, n: NodeId, ty: TermId) -> Res<TermId> {
        let n = self.convert(n, ty, crate::convert::Site::Implicit)?;
        if self.is_error(n) {
            return Ok(TermId::ERROR);
        }
        match self.fold_late(n)? {
            Some(v) => {
                let v = self.w.norm(v)?;
                if self.w.has_no_value(v) {
                    self.report_disputed(n)?;
                }
                Ok(v)
            }
            None => {
                if !self.is_rounded_by_host(n) {
                    self.not_constant(n)?;
                }
                Ok(TermId::ERROR)
            }
        }
    }
    /// The value of an initial value, if it is a number, or an array of numbers, that is known while compiling.
    pub fn try_constant(&mut self, e: ExprId, ty: TermId) -> Res<Option<TermId>> {
        let v = self.try_late_constant(e, ty)?;
        Ok(v.filter(|&t| !self.w.terms.is_specialized(t)))
    }
    /// The same, and values that depend on specialization constants.
    pub(crate) fn try_late_constant(&mut self, e: ExprId, ty: TermId) -> Res<Option<TermId>> {
        if !self.w.is_countable(self.w.innermost(ty)) && ty.as_scalar().is_none() {
            return Ok(None);
        }
        let n = self.aside(|fx| {
            let n = fx.value(e)?;
            fx.convert(n, ty, crate::convert::Site::Implicit)
        })?;
        if self.is_error(n) {
            return Ok(None);
        }
        self.fold_late(n)
    }
    /// The type of a variable that is declared without one.
    pub fn type_of_init(&mut self, e: ExprId) -> Res<TermId> {
        self.wants_type = true;
        let n = self.value(e)?;
        self.natural_type(n)
    }
    /// The type that a variable gets from its initial value.
    pub(crate) fn natural_type(&mut self, n: NodeId) -> Res<TermId> {
        if let Some((_, ty)) = self.function_value(n)? {
            return Ok(ty);
        }
        let n = self.settled(n)?;
        // What is wrong in a list has been said.
        if let NodeKind::List(items) = self.t.nodes[n].kind
            && self.t.args(items).iter().any(|&i| self.is_error(i))
        {
            return Ok(TermId::ERROR);
        }
        Ok(match self.ty(n) {
            TermId::INIT_LIST | TermId::NONE | TermId::NULL | TermId::OVERLOAD => {
                let what = self.describe(n);
                self.error(
                    30019,
                    self.span(n),
                    text!("the type of the variable cannot be taken from {what}"),
                );
                TermId::ERROR
            }
            t => t,
        })
    }

    /// Applies the generic arguments to a type declaration. `None` when there was no `<...>`.
    pub(crate) fn apply_type(
        &mut self,
        c: Cand,
        written: Option<&[NodeId]>,
        span: Span,
    ) -> Res<TermId> {
        let given = written.unwrap_or(&[]);
        let g = self.w.generics(c.sym)?;
        let own = self.w.generics_table[g].own as usize;
        let start = self.w.generics_table[g].outer as usize;
        let packs = (0..own).any(|i| self.w.generics_table[g].params[start + i].kind.is_pack());
        if given.len() > own && !packs {
            self.w.wrong_arg_count(c.sym, span, given.len())?;
            return Ok(TermId::ERROR);
        }
        match self.args_from(c, written)? {
            None => Ok(TermId::ERROR),
            Some(Ok(args)) => self.type_ref(c, args),
            Some(Err(e)) => {
                let missing = matches!(e, crate::infer::Unsolved::Missing { .. });
                // What the few arguments are does not matter when there are not enough of them.
                let params = &self.w.generics_table[g].params;
                let mine = &params[start..][..own];
                let least = mine.iter().filter(|p| p.default.is_none()).count();
                if (missing || given.len() < least) && written.is_some() && !packs {
                    self.w.wrong_arg_count(c.sym, span, given.len())?;
                    return Ok(TermId::ERROR);
                }
                let name = text!("{}", self.w.sym_name(c.sym));
                if written.is_none()
                    && let Some(d) = self.w.unfit_default(c.sym, Severity::Error)?
                {
                    let used = text!("'{name}' has no arguments here, so it needs the default");
                    self.report(
                        d.note(span, used)
                            .help("write one that does, or name the argument where it is used"),
                    );
                    return Ok(TermId::ERROR);
                }
                let d = if missing && written.is_none() {
                    Diag::error(
                        30408,
                        span,
                        text!("the generic type '{name}' needs arguments: '{name}<...>'"),
                    )
                } else if let Some((number, why)) = self.w.size_message(e) {
                    Diag::error(number, span, why)
                } else {
                    let why = self.explain(g, e);
                    let asked = e.constraint(&self.w.generics_table[g]);
                    let number = match asked {
                        _ if missing => 30075,
                        Some((_, number)) => number,
                        None => 38029,
                    };
                    let what = text!("'{name}' cannot be used with these generic arguments");
                    Diag::error(number, span, what)
                        .here(why)
                        .token(self.name_before_args(span))
                };
                self.report(d);
                Ok(TermId::ERROR)
            }
        }
    }
    /// The name in front of the generic arguments of an expression, without the scopes around it.
    fn name_before_args(&self, span: Span) -> Span {
        let spans = &self.ast.expr_spans;
        let named = spans.ids().rev().find_map(|e| match self.ast.exprs[e] {
            Expr::Generic { base, .. } if spans[e] == span => Some(self.ast.expr_tokens[base]),
            _ => None,
        });
        named.unwrap_or_else(|| self.w.sources.first_word(span))
    }
    /// All arguments of a declaration for which some were written, or why they do not fit.
    /// `None` when one of them is wrong by itself, which has been reported.
    pub(crate) fn args_from(
        &mut self,
        c: Cand,
        given: Option<&[NodeId]>,
    ) -> Res<Option<Result<ListId, crate::infer::Unsolved>>> {
        let g = self.w.generics(c.sym)?;
        let mut infer = crate::infer::Infer::new(self.w, g);
        for (i, &t) in List::from(self.w.terms.list(c.outer)).iter().enumerate() {
            infer.give(i, t);
        }
        if let Some(given) = given
            && !self.give_args(&mut infer, g, given)?
        {
            return Ok(None);
        }
        Ok(Some(infer.solve(self.w, self.cx)?.map(|s| s.args)))
    }
    /// Hands written generic arguments to the inference. Returns false when one of them is wrong, which has been reported.
    pub(crate) fn give_args(
        &mut self,
        infer: &mut crate::infer::Infer,
        g: GenericsId,
        given: &[NodeId],
    ) -> Res<bool> {
        let start = self.w.generics_table[g].outer as usize;
        let own = self.w.generics_table[g].own as usize;
        // The packs share what the other parameters leave, in equal parts.
        let params = &self.w.generics_table[g].params[start..start + own];
        let packs = params.iter().filter(|p| p.kind.is_pack()).count();
        let left = given.len().saturating_sub(own - packs);
        if packs > 0 && !left.is_multiple_of(packs) {
            let span = self.span(given[0]);
            let plural = if left == 1 { "" } else { "s" };
            let message =
                text!("{packs} packs cannot share {left} argument{plural} in equal parts");
            let d = Diag::error(30075, span, message);
            self.report(match self.name_before(span) {
                Some(name) => d.token(name),
                None => d,
            });
            return Ok(false);
        }
        let share = left.checked_div(packs).unwrap_or(0);
        let mut at = 0;
        for i in 0..own {
            let p = self.w.generics_table[g].params[start + i];
            if at >= given.len() && !p.kind.is_pack() {
                break;
            }
            if p.kind.is_pack() && share == 0 && infer.in_call {
                continue;
            }
            let take = if p.kind.is_pack() { share } else { 1 };
            let mut items = List::new();
            let mut nodes = List::new();
            let wanted = match p.kind {
                ParamKind::Value | ParamKind::ValuePack => Wanted::Value,
                _ => Wanted::Type,
            };
            for &n in &given[at..at + take] {
                let n = self.narrow(n, wanted)?;
                match p.kind {
                    ParamKind::ValuePack => match self.known_numbers(n)? {
                        Some(parts) => nodes.extend(parts),
                        None => nodes.push(n),
                    },
                    _ => nodes.push(n),
                }
            }
            for n in nodes {
                let term = match p.kind {
                    ParamKind::Value | ParamKind::ValuePack => {
                        let mut ty = infer.preview(self.w, p.ty)?.unwrap_or(p.ty);
                        if p.kind.is_pack() && self.w.terms.is_pack_type(self.ty(n)) {
                            let given = self.w.terms.pack(&[self.ty(n)]);
                            ty = self.w.terms.expand(ty, given);
                        }
                        self.constant_of(n, ty)?
                    }
                    _ => {
                        let t = self.as_type(n)?;
                        self.w.as_value_type(t)
                    }
                };
                if term.is_error() {
                    return Ok(false);
                }
                items.push(term);
            }
            at += take;
            let term = match p.kind.is_pack() {
                true => self.w.join_packs(self.cx, &items),
                false => items[0],
            };
            infer.give(start + i, term);
        }
        Ok(true)
    }
    /// Says why generic arguments could not be found.
    pub(crate) fn explain(&mut self, g: GenericsId, e: crate::infer::Unsolved) -> Text {
        use crate::infer::Unsolved::*;
        let name = |s: &Self, i: u32| {
            let n = s.w.generics_table[g].params.get(i as usize).map(|p| p.name);
            text!("{}", s.w.name(n.unwrap_or(Name::NONE)))
        };
        match e {
            Missing { param: i, .. } => text!("nothing says what '{}' is", name(self, i)),
            Empty | MaybeEmpty | OtherCount { .. } | AnyCount => {
                self.w.size_message(e).map_or(Text::new(), |(_, text)| text)
            }
            Conflict(i, a, b) => {
                if let (Term::Opened { interface: a, .. }, Term::Opened { interface: b, .. }) =
                    (self.w.terms.get(a), self.w.terms.get(b))
                    && a == b
                {
                    let (name, a) = (name(self, i), self.show(a));
                    return text!(
                        "'{name}' can only be one type, but two values of the interface '{a}' can have different types"
                    );
                }
                let (a, b) = self.show_two(a, b);
                text!("'{}' would have to be both '{a}' and '{b}'", name(self, i))
            }
            Proof(t, i) => text!("'{}' does not conform to '{}'", self.show(t), self.show(i)),
            NoStep(from, to, i) => {
                let i = self.show(i);
                let (from, to) = self.show_two(from, to);
                text!(
                    "'{from}' does not conform to '{i}', and only becomes '{to}' when the program writes the conversion"
                )
            }
            NotEqual(_, a, b) => {
                let (a, b) = self.show_two(a, b);
                text!("'{a}' and '{b}' have to be equal")
            }
            NotDerivable(_, t) => {
                text!(
                    "only functions have derivatives, and '{}' is a type of values",
                    self.show(t)
                )
            }
            NoConversion(_, to, from) => {
                let (from, to) = self.show_two(from, to);
                text!("'{from}' cannot be converted to '{to}'")
            }
            OnlyExplicit(_, to, from) => {
                let (from, to) = self.show_two(from, to);
                text!("'{from}' only becomes '{to}' when the program writes the conversion")
            }
        }
    }
    /// The declaration that a type expression is about, which can be an alias, without looking at its arguments.
    /// [`Sym::NONE`] stands for a generic parameter.
    pub(crate) fn head_of(&mut self, e: ExprId) -> Res<Option<Sym>> {
        let sym = match self.ast.exprs[e] {
            Expr::Name(name) | Expr::GlobalName(name) => {
                match self.lookup(name, self.ast.expr_spans[e])? {
                    Ok(_) => return Ok(Some(Sym::NONE)),
                    Err(c) => {
                        let mut types = c.iter().filter(|c| self.w.kind(c.sym).is_type());
                        types.next().or(c.first()).map(|c| c.sym)
                    }
                }
            }
            Expr::Generic { base, .. } | Expr::ModType { base, .. } | Expr::Paren(base) => {
                return self.head_of(base);
            }
            Expr::Index { .. } => Some(self.w.library_type("array", |k| k.array)),
            Expr::PtrType(_) => Some(self.w.library_type("ptr", |k| k.ptr)),
            Expr::Tuple { .. } => Some(self.w.library_type("tuple", |k| k.tuple)),
            Expr::Member { .. } => {
                let n = self.aside(|fx| fx.expr_as(e, Wanted::Type))?;
                match self.t.nodes[n].kind {
                    NodeKind::Type(t) => return Ok(self.w.head(t).map(|(s, _)| s)),
                    NodeKind::Overload(set) => Some(self.t.cands(set)[0].sym),
                    _ => None,
                }
            }
            _ => None,
        };
        Ok(sym)
    }

    // Expressions.

    /// An expression that has to have a value.
    pub fn value(&mut self, e: ExprId) -> Res<NodeId> {
        let n = self.expr_as(e, Wanted::Value)?;
        self.need_value(n)
    }
    /// An expression whose value will be converted to a type.
    pub(crate) fn value_for(&mut self, e: ExprId, ty: TermId) -> Res<NodeId> {
        let outer = self.expect(Some(ty));
        let n = self.expr_as(e, Wanted::Like(ty))?;
        self.expect(outer);
        self.need_value_or(n, 30019)
    }
    /// An expression whose value something takes that knows which types it can have.
    pub(crate) fn passed(&mut self, e: ExprId) -> Res<NodeId> {
        let n = self.expr_as(e, Wanted::Value)?;
        self.need_value_or(n, 30019)
    }
    pub(crate) fn need_value(&mut self, n: NodeId) -> Res<NodeId> {
        self.need_value_or(n, 30106)
    }
    /// The same with the number for a type or a namespace, which is another one where the type of the value is known.
    fn need_value_or(&mut self, n: NodeId, code: u32) -> Res<NodeId> {
        let node = self.t.nodes[n];
        match node.kind {
            NodeKind::Type(t) => {
                let t = self.show(t);
                self.report(
                    Diag::error(
                        code,
                        node.span,
                        text!("a value is needed here, but '{t}' is a type"),
                    )
                    .help(text!("'{t}(...)' makes a value of this type")),
                );
                Ok(self.error_node(node.span))
            }
            NodeKind::Scope(s) => {
                let name = text!("{}", self.w.sym_name(s));
                self.error(
                    code,
                    node.span,
                    text!("a value is needed here, but '{name}' is a namespace"),
                );
                Ok(self.error_node(node.span))
            }
            NodeKind::Overload(set) if self.w.kind(self.t.cands(set)[0].sym).is_type() => {
                let name = text!("{}", self.w.sym_name(self.t.cands(set)[0].sym));
                self.error(
                    code,
                    node.span,
                    text!("a value is needed here, but '{name}' is a type"),
                );
                Ok(self.error_node(node.span))
            }
            _ => {
                // What is known about the type is more than its name says when something declares it equal to another one.
                let t = self.w.canon(self.cx, node.ty)?;
                Ok(self.place_as(n, t))
            }
        }
    }

    /// An expression at a place that does not say which of several meanings of a name is meant.
    pub fn expr(&mut self, e: ExprId) -> Res<NodeId> {
        self.expr_as(e, Wanted::Any)
    }
    /// An expression at a place that only some meanings of a name fit.
    pub(crate) fn expr_as(&mut self, e: ExprId, wanted: Wanted) -> Res<NodeId> {
        let n = self.expr_in(e, wanted)?;
        self.narrow(n, wanted)
    }
    /// An expression of which [`Fx::narrow`] still has to say what it means if it is a name with several meanings.
    pub(crate) fn undecided(&mut self, e: ExprId) -> Res<NodeId> {
        self.expr_in(e, Wanted::Any)
    }
    fn expr_in(&mut self, e: ExprId, wanted: Wanted) -> Res<NodeId> {
        self.w.check(|| self.t.bytes())?;
        let span = self.ast.expr_spans[e];
        let token = self.ast.expr_tokens[e].start;
        let around = core::mem::replace(&mut self.current, (span, token));
        self.w.depth += 1;
        let r = self.expr_at(e, span, wanted);
        self.w.depth -= 1;
        self.current = around;
        self.w.check_height(span);
        r
    }
    /// An operator between two values, together with everything to its left.
    ///
    /// `a + b + c` nests to the left, and generated code has sums of thousands of values.
    /// The loop keeps the use of the stack, and the depth of the questions, the same for every length.
    fn chain(&mut self, e: ExprId) -> Res<NodeId> {
        let (mut first, mut chain) = (e, List::new());
        while let Expr::Binary { op, left, right } = self.ast.exprs[first] {
            chain.push((op, right, first));
            first = left;
        }
        // Only `&` and a comma can stand between two types.
        let mut l = match chain.last() {
            Some((BinaryOp::BitAnd | BinaryOp::Comma, ..)) => self.expr(first)?,
            _ => self.value(first)?,
        };
        for (op, right, e) in chain.into_iter().rev() {
            let span = self.ast.expr_spans[e];
            if let (BinaryOp::BitAnd, NodeKind::Type(t)) = (op, self.t.nodes[l].kind) {
                let r = self.type_expr(right)?;
                let sides = [(t, self.span(l)), (r, self.ast.expr_spans[right])];
                let t = self.w.both(sides);
                l = self.node(NodeKind::Type(t), TermId::TYPE, span);
                continue;
            }
            if op != BinaryOp::Comma || !matches!(self.t.nodes[l].kind, NodeKind::Type(_)) {
                l = self.need_value(l)?;
                l = self.settled(l)?;
            }
            let r = self.expr_as(right, Wanted::Value)?;
            if let (BinaryOp::Comma, NodeKind::Type(t)) = (op, self.t.nodes[r].kind) {
                // All of it stands for the type then, and `slangc` does not run what is before the comma either.
                self.warn_about_comma(span);
                l = self.node(NodeKind::Type(t), TermId::TYPE, span);
                continue;
            }
            l = self.need_value(l)?;
            let r = self.need_value(r)?;
            let r = self.settled(r)?;
            self.current = (span, self.ast.expr_tokens[e].start);
            l = self.binary(op, l, r, span)?;
        }
        Ok(l)
    }
    /// Keeps what a function needs out of the frame of `expr_at`, which lies on the stack once for each level of an expression.
    ///
    /// The optimizer would put a function with only one caller into this frame, and then a small stack does not hold the levels that are allowed.
    #[inline(never)]
    fn apart<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        f(self)
    }
    fn expr_at(&mut self, e: ExprId, span: Span, wanted: Wanted) -> Res<NodeId> {
        match self.ast.exprs[e] {
            Expr::Error => Ok(self.error_node(span)),
            Expr::Name(name) => self.name_as(name, span, wanted),
            Expr::GlobalName(name) => {
                let root = self.w.modules[self.w.units[self.unit].module].root;
                let mut out = List::new();
                self.named(root, name, ListId::EMPTY, &mut out)?;
                self.named_in_library(name, &mut out);
                if out.is_empty() {
                    return self.undefined(name, span, wanted);
                }
                self.entity(out, span)
            }
            Expr::Int(n, suffix, radix) => {
                Ok(self.apart(|s| s.int_literal(n, suffix, radix, span)))
            }
            Expr::Float(bits, suffix) => {
                let s = match suffix {
                    FloatSuffix::Half => Scalar::F16,
                    FloatSuffix::Double => Scalar::F64,
                    _ => Scalar::F32,
                };
                let ty = TermId::scalar(s);
                let bits = s.float_bits(f64::from_bits(bits));
                let v = self.w.terms.value(ty, bits);
                Ok(self.constant_node(v, ty, span))
            }
            Expr::Str(text) => {
                let v = self.w.terms.add(Term::Text(text));
                Ok(self.constant_node(v, TermId::STRING, span))
            }
            Expr::Bool(b) => {
                let v = self.w.terms.bool(b);
                Ok(self.constant_node(v, TermId::BOOL, span))
            }
            Expr::Null => Ok(self.constant_node(TermId::NULL, TermId::NULL, span)),
            Expr::None => Ok(self.constant_node(TermId::NONE, TermId::NONE, span)),
            Expr::This => {
                let n = self.this_node(span)?;
                if self.notes() {
                    self.note_this(n, span);
                }
                Ok(n)
            }
            Expr::ThisType => {
                let mut s = self.scope;
                // There is no such type yet where a declaration says what it extends, what it inherits from and what its parameters are.
                if !s.is_none() && self.w.kind(s) == Kind::Base {
                    s = self.w.syms[s].parent;
                }
                if !s.is_none() && self.w.kind(s).has_members() {
                    s = self.w.syms[s].parent;
                }
                while !s.is_none() && !self.w.kind(s).has_members() {
                    s = self.w.syms[s].parent;
                }
                // The word is not reserved: a parameter can have this name anywhere, and everything else outside of types.
                let name = self.w.attrs.this_type;
                let is_parameter = self.names.iter().any(|&(n, _)| n == name);
                if is_parameter || s.is_none() && self.is_declared(name, span)? {
                    return self.name_as(name, span, wanted);
                }
                if s.is_none() {
                    self.error(30015, span, "'This' only exists inside of a type");
                    return Ok(self.error_node(span));
                }
                let t = self.w.this_type(s)?;
                if self.notes() {
                    self.note_type(t, span);
                }
                Ok(self.node(NodeKind::Type(t), TermId::TYPE, span))
            }
            Expr::ReturnVal => self.apart(|s| s.result_place(span)),
            Expr::Member {
                base,
                name,
                via,
                at,
            } => {
                let of_type = match self.ast.exprs[base] {
                    Expr::This => self.type_of_this(name, span)?,
                    _ => None,
                };
                let b = match of_type {
                    Some(n) => n,
                    None => self.undecided(base)?,
                };
                if let NodeKind::Unclear(set) = self.t.nodes[b].kind {
                    return self.member_of_several(b, set, name, span);
                }
                match self.is_function(b) {
                    true => self.member_of_function(b, name, span),
                    false => {
                        let arrow = (via == Via::Arrow).then_some(at);
                        self.member(b, name, arrow, span)
                    }
                }
            }
            Expr::Index { base, args } => {
                let b = self.expr(base)?;
                self.index(b, args, span)
            }
            Expr::Call { func, args } => self.apart(|s| s.call(func, args, span)),
            Expr::Generic { base, args } => self.apart(|s| s.generic(base, args, span)),
            Expr::Unary { op, arg } => self.unary(op, arg, span),
            Expr::Binary { .. } => self.chain(e),
            Expr::Assign { op, left, right } => self.apart(|s| s.assign(op, left, right, span)),
            Expr::Select { cond, yes, no } => self.select(cond, yes, no, span),
            Expr::Cast { ty, value } => {
                let t = self.value_type(ty)?;
                let v = self.passed(value)?;
                self.cast(t, v, value, span)
            }
            // Parentheses keep a place a place. Only the marked range grows.
            Expr::Paren(e) => {
                let n = self.expr_in(e, wanted)?;
                let node = &mut self.t.nodes[n];
                node.span = span;
                node.literal = false;
                Ok(n)
            }
            Expr::Tuple { args } => self.tuple(args, span),
            Expr::List { args } => {
                let mut items = List::new();
                for &a in List::from(self.ast.args(args)).iter() {
                    items.push(self.passed(a)?);
                }
                let (items, before) = self.spread_values(&items);
                if let Some(&n) = before.first() {
                    let what = "a list with a call that gives a pack without elements";
                    return Ok(self.unsupported(
                        self.span(n),
                        what,
                        "make the call a statement before the list",
                    ));
                }
                let items = self.refs(&items);
                Ok(self.node(NodeKind::List(items), TermId::INIT_LIST, span))
            }
            Expr::Lambda { body, owner } => self.apart(|s| s.lambda(owner, body, span)),
            Expr::Special { what, args } => self.apart(|s| s.special(what, args, span)),
            Expr::Is { value, ty } => {
                let v = self.expr(value)?;
                let is_type = match self.t.nodes[v].kind {
                    NodeKind::Type(_) => true,
                    NodeKind::Overload(set) => self.w.kind(self.t.cands(set)[0].sym).is_type(),
                    _ => false,
                };
                if is_type {
                    let (t, wanted) = (self.as_type(v)?, self.type_expr(ty)?);
                    return self.type_is(t, wanted, span);
                }
                let v = self.need_value(v)?;
                let t = self.type_expr(ty)?;
                self.value_is(v, t, span)
            }
            Expr::As { value, ty } => {
                let v = self.value(value)?;
                let t = self.type_expr(ty)?;
                self.value_as(v, t, span)
            }
            Expr::Try(e) => self.apart(|s| s.try_call(e, span)),
            Expr::NoDiff(e) => self.apart(|s| s.no_diff(e, span)),
            Expr::Expand(e) => self.apart(|s| s.expand(e, span)),
            Expr::Each(e) => self.apart(|s| s.each(e, span)),
            Expr::New { ty, args } => self.apart(|s| s.new_object(ty, args, span)),
            Expr::SpirvAsm { block, .. } => self.apart(|s| s.spirv_asm(block, span)),
            Expr::Let(d) => self.apart(|s| s.let_condition(d, span)),
            Expr::PtrType(e) => {
                let t = self.value_type(e)?;
                if self.w.is_class(t) {
                    let what = text!(
                        "a value of the class '{}' is already a reference",
                        self.show(t)
                    );
                    let d = Diag::error(30400, span, what).token(self.token_of(span));
                    self.report(d.help("remove the '*'"));
                    return Ok(self.error_node(span));
                }
                let t = self.w.pointer(t)?;
                Ok(self.node(NodeKind::Type(t), TermId::TYPE, span))
            }
            Expr::FuncType { params, result } => {
                let mut ps = List::new();
                for p in List::from(self.ast.args(params)) {
                    ps.push(match self.ast.exprs[p] {
                        Expr::ModType { mods, base } => {
                            self.check_passing(mods);
                            let t = self.type_with_words(mods, base)?;
                            self.w.as_value_type(t)
                        }
                        _ => self.value_type(p)?,
                    });
                }
                let result = self.value_type(result)?;
                let params = self.w.terms.add_list(&ps);
                let t = self.w.terms.add(Term::Func {
                    params,
                    result,
                    throws: TermId::VOID,
                });
                Ok(self.node(NodeKind::Type(t), TermId::TYPE, span))
            }
            Expr::ModType { mods, base } => {
                self.refuse_passing(mods);
                let t = self.type_with_words(mods, base)?;
                Ok(self.node(NodeKind::Type(t), TermId::TYPE, span))
            }
            // Both say how the interface may be used, not what a value of it is.
            Expr::SomeType(e) | Expr::DynType(e) => {
                let t = self.value_type(e)?;
                Ok(self.node(NodeKind::Type(t), TermId::TYPE, span))
            }
            // Variables with an initial value and the parameters of accessors have been looked at before.
            Expr::InferredType => {
                let name = Text::from(self.w.sources.text(span));
                let what = text!("nothing says which type the parameter '{name}' has");
                self.report(
                    Diag::error(30621, span, what)
                        .help("write the type behind a colon, as in 'name: int'"),
                );
                Ok(self.error_node(span))
            }
        }
    }
    fn type_with_words(&mut self, mods: Range<ModId>, base: ExprId) -> Res<TermId> {
        self.refuse_const(mods);
        self.refuse_words(mods);
        let mut t = self.type_expr(base)?;
        for m in List::from(self.ast.mods.slice(mods)) {
            self.w.check_matrix_word(self.cx, &m, t, Severity::Error);
            if let ModKind::Word(w) = m.kind {
                t = self.w.with_word(t, w);
            }
        }
        Ok(t)
    }
    /// Checks an expression of which only the value stays, as a part of a type. The code does not need what it names.
    pub(crate) fn for_type(&mut self, check: impl FnOnce(&mut Self) -> Res<NodeId>) -> Res<NodeId> {
        let before = self.t.unused.len();
        let n = check(self)?;
        self.t.unused.truncate(before);
        Ok(n)
    }
    /// Whether the code belongs to the body of a function, also inside of a type that is declared there.
    fn is_in_body(&self) -> bool {
        let root = self.ast.root;
        root.is_some_and(|r| self.ast.decls[r].kind == DeclKind::Scope)
    }
    fn generic(
        &mut self,
        base: ExprId,
        args: Range<slag_syntax::ArgId>,
        span: Span,
    ) -> Res<NodeId> {
        let b = self.expr_as(base, Wanted::Generic)?;
        if self.notes() {
            self.note_generic(base, b, args, span)?;
        }
        let node = self.t.nodes[b];
        if let Expr::Member { .. } = self.ast.exprs[base]
            && !matches!(
                node.kind,
                NodeKind::Error | NodeKind::Overload(_) | NodeKind::Type(_) | NodeKind::Scope(_)
            )
        {
            // `<` compares this value, which only shows now that its type is known.
            let at = self.ast.expr_spans[base];
            let known = &self.w.comparisons[..self.w.reading as usize];
            // In `a.b<c> d` the parser sees a type whatever it knows, so reading that again would never come to an end.
            // Nobody reads a declaration outside of bodies again.
            if self.is_in_body() && !known.contains(&at) {
                self.w.comparisons.push(at);
                return Ok(self.error_node(span));
            }
        }
        let mut given = List::new();
        let mut is_wrong = false;
        for a in List::from(self.ast.args(args)) {
            let n = self.for_type(|f| f.type_or_value(a))?;
            is_wrong |= self.is_error(n);
            given.push(n);
        }
        match node.kind {
            NodeKind::Error => Ok(b),
            // Which declaration fits cannot be said without them.
            _ if is_wrong => Ok(self.error_node(span)),
            // `struct Type<>` has no parameters, and is used as `Type<>`.
            NodeKind::Type(_) if given.is_empty() => Ok(b),
            NodeKind::Overload(set) => {
                let c = self.t.cands(set)[0];
                if self.w.kind(c.sym).is_type() {
                    let t = self.apply_type(c, Some(&given), span)?;
                    if t.is_error() {
                        return Ok(self.error_node(span));
                    }
                    return Ok(self.node(NodeKind::Type(t), TermId::TYPE, span));
                }
                let given = self.refs(&given);
                let cands: List<Cand> = self
                    .t
                    .cands(set)
                    .iter()
                    .map(|&c| Cand { given, ..c })
                    .collect();
                let range = self.t.cands.extend(cands);
                let set = self.t.sets.push(range);
                Ok(self.node(NodeKind::Overload(set), TermId::OVERLOAD, span))
            }
            _ => {
                let what = self.describe(b);
                let what =
                    text!("generic arguments need a generic declaration, but this is {what}");
                let d = Diag::error(39999, node.span, what);
                let d = self.with_place(b, d);
                self.report(d);
                Ok(self.error_node(span))
            }
        }
    }

    // Members.

    /// Follows buffers, references, pointers and names of resources to the value that has the members.
    pub(crate) fn auto_deref(&mut self, n: NodeId) -> Res<NodeId> {
        self.deref_until(n, |_, _| false)
    }
    /// Like `auto_deref`, but stops at the first value on the way that is what somebody looks for.
    fn deref_until(
        &mut self,
        n: NodeId,
        is_wanted: impl Fn(&World, TermId) -> bool,
    ) -> Res<NodeId> {
        let mut n = n;
        loop {
            let ty = self.ty(n);
            let span = self.span(n);
            if is_wanted(self.w, ty) {
                return Ok(n);
            } else if let Some(inner) = self.opened(n, span) {
                n = inner;
            } else if let Some(inner) = self.w.pointee(ty) {
                // Upstream does not ask here whether the pointer is only for reading.
                n = self.placed(NodeKind::Deref(n), inner, span, Place::Var);
            } else if self.w.named_resource(ty).is_some() {
                // The library has an operator that finds the resource, and a program can say how.
                n = self.operator_call("*", &[n], span, flag::PREFIX)?;
            } else {
                return Ok(n);
            }
        }
    }
    /// Selects a member. `arrow` is the place of `->` if that stands before the name.
    fn member(&mut self, base: NodeId, name: Name, arrow: Option<Loc>, span: Span) -> Res<NodeId> {
        if self.notes() {
            self.offer_members(base, span)?;
        }
        let node = self.t.nodes[base];
        match node.kind {
            NodeKind::Error => return Ok(self.error_node(span)),
            NodeKind::Scope(_) | NodeKind::Overload(_) if self.scopes_of(base).is_some() => {
                let scopes = self.scopes_of(base).unwrap_or_default();
                let mut out = List::new();
                for &s in &scopes {
                    self.named(s, name, ListId::EMPTY, &mut out)?;
                }
                let s = scopes[0];
                if out.is_empty() {
                    let (n, s) = (
                        text!("{}", self.w.name(name)),
                        text!("{}", self.w.sym_name(s)),
                    );
                    let at = self.token_of(span);
                    self.error(30027, at, text!("'{n}' is not declared in '{s}'"));
                    return Ok(self.error_node(span));
                }
                return self.entity(out, span);
            }
            NodeKind::Type(_) | NodeKind::Overload(_) => {
                let ty = self.as_type(base)?;
                if ty.is_error() {
                    return Ok(self.error_node(span));
                }
                let found = self.members(ty, None, name)?;
                if found.is_empty() {
                    if self.w.name(name) == "operator[]"
                        && !self.members(ty, None, self.w.attrs.subscript)?.is_empty()
                    {
                        let at = self.token_of(span);
                        self.error(
                            30100,
                            at,
                            "a subscript belongs to a value, but there is no value here",
                        );
                        return Ok(self.error_node(span));
                    }
                    self.no_member(name, ty, span, true)?;
                    return Ok(self.error_node(span));
                }
                return self.entity(found, span);
            }
            _ => {}
        }
        if self.is_error(base) {
            return Ok(self.error_node(span));
        }
        // A `ConstantBuffer` is followed like a pointer.
        let points = self.w.pointee(node.ty).or(self.w.buffer_content(node.ty));
        let points = points.or(self.w.named_resource(node.ty));
        if let Some(at) = arrow
            && points.is_none()
        {
            let t = self.show(node.ty);
            let at = self.w.sources.token(at);
            let what = text!("'->' needs a pointer, but this is a value of type '{t}'");
            let mut d = Diag::error(30101, at, what)
                .token(at)
                .help("use '.' to select a member of a value");
            if !self.members(node.ty, Some(base), name)?.is_empty() {
                d = d.fix(at, ".");
            }
            self.report(d);
            return Ok(self.error_node(span));
        }
        let base = self.auto_deref(base)?;
        let base = self.plain(base);
        let base = self.open(base);
        let ty = self.ty(base);
        let part = match self.swizzle(base, name, span)? {
            None => self.tuple_parts(base, name, span)?,
            part => part,
        };
        if let Some(n) = part {
            if self.notes() {
                self.note_part(base, n, span);
            }
            return Ok(n);
        }
        let found = self.members(ty, Some(base), name)?;
        if found.is_empty() {
            self.no_member(name, ty, span, false)?;
            return Ok(self.error_node(span));
        }
        self.entity(found, span)
    }
    /// The namespaces or the module that an expression names.
    pub(crate) fn scopes_of(&self, n: NodeId) -> Option<List<Sym>> {
        match self.t.nodes[n].kind {
            NodeKind::Scope(s) => Some(List::from([s])),
            NodeKind::Overload(set) => {
                let cands = self.t.cands(set);
                (self.w.kind(cands[0].sym) == Kind::Namespace)
                    .then(|| cands.iter().map(|c| c.sym).collect())
            }
            _ => None,
        }
    }
    /// `tuple._1` is an element, and `tuple._2_0` a new tuple of some of them.
    fn tuple_parts(&mut self, base: NodeId, name: Name, span: Span) -> Res<Option<NodeId>> {
        let Some(pack) = self.w.tuple_pack(self.ty(base)) else {
            return Ok(None);
        };
        // Nobody can say which element comes after a pack whose length is not known.
        let mut types = self.w.terms.entries(pack);
        let known = types.iter().position(|&t| self.w.terms.is_pack_type(t));
        types.truncate(known.unwrap_or(types.len()));
        let Some(picks) = part_numbers(self.w.name(name)) else {
            return Ok(None);
        };
        if picks.iter().any(|&i| i as usize >= types.len()) {
            let (n, t) = (text!("{}", self.w.name(name)), self.show(self.ty(base)));
            let at = self.token_of(span);
            self.error(30052, at, text!("'{t}' has no element '{n}'"));
            return Ok(Some(self.error_node(span)));
        }
        if let &[index] = &picks[..] {
            let (ty, place) = (types[index as usize], self.t.nodes[base].place);
            return Ok(Some(self.placed(
                NodeKind::Part { base, index },
                ty,
                span,
                place,
            )));
        }
        let picked: List<TermId> = picks.iter().map(|&i| types[i as usize]).collect();
        let Some(ty) = self.tuple_of(&picked) else {
            return Ok(None);
        };
        // Two new values for one element would leave open which of them it gets.
        let is_distinct = (1..picks.len()).all(|i| !picks[..i].contains(&picks[i]));
        let place = match self.t.nodes[base].place {
            Place::Var if !is_distinct => Place::Value,
            p => p,
        };
        let numbers: List<TermId> = picks.iter().map(|&i| self.w.terms.int(i as i64)).collect();
        let picks = self.w.terms.add_list(&numbers);
        Ok(Some(self.placed(
            NodeKind::Parts { base, picks },
            ty,
            span,
            place,
        )))
    }
    /// A variable without a name for a value that is used more than once, and an expression that reads it.
    pub(crate) fn hidden_local(&mut self, value: NodeId) -> (LocalId, NodeId) {
        let (ty, span) = (self.ty(value), self.span(value));
        let l = self.t.locals.push(Local {
            opened: None,
            name: Name::NONE,
            ty,
            span,
            pass: None,
            is_shared: false,
            is_precise: false,
            place: Place::Fixed,
            value: None,
            init: None,
        });
        (l, self.placed(NodeKind::Local(l), ty, span, Place::Fixed))
    }
    /// `is_static` says that the name stands behind a type, and not behind a value.
    fn no_member(&mut self, name: Name, ty: TermId, span: Span, is_static: bool) -> Res<()> {
        if let Some(interface) = self.untested(ty, name)? {
            let (name, ty) = (text!("{}", self.w.name(name)), self.show(ty));
            let interface = self.show(interface);
            self.report(
                Diag::error(
                    30403,
                    self.token_of(span),
                    text!("'{name}' is only there when '{ty}' conforms to '{interface}', which has not been tested here"),
                )
                .help(text!("use it inside of 'if ({ty} is {interface})'")),
            );
            return Ok(());
        }
        if self.w.has_unknown_bases(self.cx, ty)? {
            return Ok(());
        }
        let mut d = Diag::error(
            30027,
            self.token_of(span),
            text!(
                "'{}' is not a member of '{}'",
                self.w.name(name),
                self.show(ty)
            ),
        );
        let wanted = text!("{}", self.w.name(name));
        let mut best: Option<(usize, Name)> = None;
        if let Ok(facets) = self.w.facets(self.cx, ty) {
            for f in facets.iter() {
                for &c in self.w.children_of(f.scope) {
                    let n = self.w.syms[c].name;
                    if let Some(d) = distance(&wanted, self.w.name(n), 2)
                        && best.is_none_or(|(b, _)| d < b)
                    {
                        best = Some((d, n));
                    }
                }
            }
        }
        if let Some((_, n)) = best {
            let near = text!("{}", self.w.name(n));
            let help = text!("did you mean '{near}'?");
            d = d.help(help).fix(self.token_of(span), near);
        }
        if let Term::Ref { sym, .. } = self.w.terms.get(ty)
            && self.w.kind(sym) == Kind::Assoc
        {
            let interface = text!("{}", self.w.sym_name(self.w.syms[sym].parent));
            d = d.help(text!(
                "each type that conforms to '{interface}' has its own '{}', so write the name of such a type in the place of '{interface}'",
                self.w.sym_name(sym)
            ));
        }
        // A constraint on a pack is one for each of its elements.
        let (param, is_element) = match self.w.terms.get(ty) {
            Term::Each { pack, .. } => (pack, true),
            _ => (ty, false),
        };
        let d = match self.w.terms.get(param) {
            Term::Param(_) => self.suggest_constraints(d, name, param, span, is_static)?,
            Term::Pack(_) if is_element => {
                d.help("only what an interface of all these types declares can be used here")
            }
            _ => d,
        };
        self.report(d);
        Ok(())
    }
    /// Names the interfaces with which a generic parameter would have a member.
    fn suggest_constraints(
        &mut self,
        mut d: Diag,
        name: Name,
        ty: TermId,
        span: Span,
        is_static: bool,
    ) -> Res<Diag> {
        // The constraint stands at the declaration with the parameter, where a name can mean something else than here.
        let Some(place) = self.scope_of_param(ty)? else {
            return Ok(d);
        };
        // Those that are always there are for the library itself, but a program that imports a module of it wants what is inside.
        self.w.read_imported();
        let always = self.w.libraries(self.w.units[self.unit].module);
        let interfaces = self.w.syms.iter();
        let interfaces = interfaces.filter(|(_, s)| s.kind == Kind::Interface);
        let interfaces: List<Sym> = interfaces
            .map(|(s, _)| s)
            .filter(|&s| !always.contains(&self.w.module_of(s)))
            .collect();
        let mut found: List<(Text, Sym)> = List::new();
        for i in interfaces {
            let members = List::from(self.w.named_in(i, name));
            // `T.make()` finds only what needs no value.
            let needs_no_value = |m: Sym| {
                self.w.has(m, flag::STATIC) || matches!(self.w.kind(m), Kind::Assoc | Kind::Ctor)
            };
            let fits = members.iter().any(|&m| !is_static || needs_no_value(m));
            if fits && self.is_named_at(place, i, span)? {
                found.push((text!("{}", self.w.sym_name(i)), i));
            }
        }
        found.sort();
        let at = self.token_of(span);
        let (name, ty) = (text!("{}", self.w.name(name)), self.show(ty));
        for (interface, i) in found {
            let g = self.w.generics(i)?;
            d = match self.w.generics_table[g].own {
                0 => d.note_code(30032, at, text!("'{interface}' has '{name}', so 'where {ty} : {interface}' would allow this")),
                _ => d.note_code(30033, at, text!("the generic interface '{interface}' has '{name}', so a constraint on '{ty}' with the right arguments for it would allow this")),
            };
        }
        Ok(d)
    }
    /// The declaration that has a generic parameter.
    fn scope_of_param(&mut self, ty: TermId) -> Res<Option<Sym>> {
        let Term::Param(i) = self.w.terms.get(ty) else {
            return Ok(None);
        };
        let name = self.w.generics_table[self.cx].params[i as usize].name;
        let mut s = self.scope;
        while !s.is_none() {
            if self.generic_param(s, name)? == Some(i) {
                return Ok(Some(s));
            }
            s = self.w.syms[s].parent;
        }
        Ok(None)
    }
    /// Whether the name of a declaration means it and nothing else in a scope.
    fn is_named_at(&mut self, scope: Sym, s: Sym, span: Span) -> Res<bool> {
        let name = self.w.syms[s].name;
        let quiet = core::mem::replace(&mut self.quiet, true);
        let here = core::mem::replace(&mut self.scope, scope);
        let found = self.lookup(name, span);
        let found = match found? {
            Ok(_) => List::new(),
            Err(cands) => self.visible(cands, span)?,
        };
        self.quiet = quiet;
        self.scope = here;
        Ok(found.len() == 1 && found[0].sym == s)
    }
    /// Components of a vector, elements of a matrix, or a scalar repeated.
    fn swizzle(&mut self, base: NodeId, name: Name, span: Span) -> Res<Option<NodeId>> {
        let ty = self.ty(base);
        let place = self.t.nodes[base].place;
        let text = text!("{}", self.w.name(name));
        if let Some([elem, rows, cols, _]) = self.w.as_matrix(ty) {
            let (Some(r), Some(c)) = (self.w.terms.as_int(rows), self.w.terms.as_int(cols)) else {
                return Ok(None);
            };
            let Some(picks) = matrix_picks(&text, r as u32, c as u32) else {
                return Ok(None);
            };
            let ty = match picks.len() {
                1 => elem,
                n => {
                    let n = self.w.terms.int(n as i64);
                    self.w.vector(elem, n)
                }
            };
            let place = if picks.is_distinct() {
                place
            } else {
                Place::Value
            };
            return Ok(Some(self.placed(
                NodeKind::Picks { base, picks },
                ty,
                span,
                place,
            )));
        }
        let (elem, len) = match self.w.as_vector(ty) {
            Some((e, n)) => match self.w.terms.as_int(n) {
                Some(n) => (e, n as u32),
                // The length is not known. Only a component that every vector has can be selected.
                None => (e, 1),
            },
            // Upstream counts `void` as a scalar, so `f().x` calls a function that returns nothing.
            None if ty.as_scalar().is_some() || ty == TermId::VOID => (ty, 1),
            None => return Ok(None),
        };
        let is_glsl = self.w.units[self.unit].options.glsl;
        let Some(mask) = vector_mask(&text, is_glsl) else {
            return Ok(None);
        };
        if mask.iter().any(|c| c >= len) {
            // An extension can give the type a member that is called like a component of a longer vector.
            if !self.members(ty, Some(base), name)?.is_empty() {
                return Ok(None);
            }
            let t = self.show(ty);
            let at = self.token_of(span);
            self.error(30027, at, text!("'{t}' has no component '{text}'"));
            return Ok(Some(self.error_node(span)));
        }
        if ty == TermId::VOID {
            return Ok(Some(base));
        }
        let ty = match mask.len() {
            1 => elem,
            n => {
                let n = self.w.terms.int(n as i64);
                self.w.vector(elem, n)
            }
        };
        let place = if mask.is_distinct() {
            place
        } else {
            Place::Value
        };
        Ok(Some(self.placed(
            NodeKind::Swizzle { base, mask },
            ty,
            span,
            place,
        )))
    }

    // Subscripts.

    fn index(&mut self, base: NodeId, args: Range<slag_syntax::ArgId>, span: Span) -> Res<NodeId> {
        let node = self.t.nodes[base];
        let args = List::from(self.ast.args(args));
        let is_type = match node.kind {
            NodeKind::Error => {
                if self.notes() {
                    self.note_values(&args)?;
                }
                return Ok(self.error_node(span));
            }
            NodeKind::Type(_) => true,
            NodeKind::Overload(s) => self.w.kind(self.t.cands(s)[0].sym).is_type(),
            _ => false,
        };
        if is_type {
            let elem = self.as_type(base)?;
            let elem = self.w.as_value_type(elem);
            let len = match &args[..] {
                [] => TermId::UNSIZED,
                [e] => self.length(*e)?,
                _ => {
                    self.error(30013, span, "an array has one length");
                    TermId::ERROR
                }
            };
            if elem == TermId::VOID {
                self.error(
                    30009,
                    node.span,
                    "'void' has no values, so there is no array of it",
                );
                return Ok(self.error_node(span));
            }
            if len.is_error() || elem.is_error() {
                return Ok(self.error_node(span));
            }
            let t = self.w.array(elem, len);
            return Ok(self.node(NodeKind::Type(t), TermId::TYPE, span));
        }
        let mut given = List::new();
        for a in args {
            given.push(self.passed(a)?);
        }
        let base = self.indexed(base)?;
        if self.is_error(base) || given.iter().any(|&n| self.is_error(n)) {
            return Ok(self.error_node(span));
        }
        if let Some(n) = self.element(base, &given, span)? {
            return Ok(n);
        }
        let ty = self.ty(base);
        let cands = self.members(ty, Some(base), self.w.attrs.subscript)?;
        if cands.is_empty() {
            let t = self.show(ty);
            self.error(
                30013,
                span,
                text!("a value of type '{t}' cannot be indexed"),
            );
            return Ok(self.error_node(span));
        }
        self.resolve(cands, &given, span, node.span)
    }
    /// The value whose elements are meant when an expression stands before `[`.
    pub(crate) fn indexed(&mut self, n: NodeId) -> Res<NodeId> {
        // A pointer is indexed like an array, also one that is the content of a buffer.
        let n = self.deref_until(n, |w, ty| w.pointee(ty).is_some())?;
        let n = self.plain(n);
        Ok(match self.w.pointee(self.ty(n)) {
            Some(_) => n,
            None => self.open(n),
        })
    }
    /// The same place with a type that says nothing about how a texture stores the numbers.
    pub(crate) fn plain(&mut self, n: NodeId) -> NodeId {
        self.place_as(n, self.w.plain_type(self.ty(n)))
    }
    /// The element of an array, vector or matrix, or behind a pointer. `None` for everything else, where only a subscript could say what is meant.
    pub(crate) fn element(
        &mut self,
        base: NodeId,
        given: &[NodeId],
        span: Span,
    ) -> Res<Option<NodeId>> {
        let ty = self.ty(base);
        let elem = if let Some((elem, _)) = self.w.as_array(ty) {
            Some(elem)
        } else if let Some(elem) = self.w.pointee(ty) {
            Some(elem)
        } else if let Some((elem, _)) = self.w.as_vector(ty).or_else(|| self.w.as_coop_vec(ty)) {
            Some(elem)
        } else if let Some([elem, _, cols, _]) = self.w.as_matrix(ty) {
            Some(self.w.vector(elem, cols))
        } else {
            None
        };
        let (Some(elem), &[i]) = (elem, given) else {
            return Ok(None);
        };
        // An enum becomes the number behind it, whose type need not be `int`.
        let i = match self.w.is_enum(self.ty(i)) {
            Some(e) => {
                let tag = self.w.tag_type(e)?;
                self.convert(i, tag, crate::convert::Site::Argument)?
            }
            None => i,
        };
        let index = if self.ty(i).as_scalar().is_some_and(Scalar::is_int) {
            i
        } else {
            let int = TermId::scalar(Scalar::I32);
            self.convert(i, int, crate::convert::Site::Argument)?
        };
        if self.is_error(index) {
            return Ok(Some(self.error_node(span)));
        }
        let place = match self.w.points_to(ty) {
            Some((_, place)) => place,
            None => self.t.nodes[base].place,
        };
        Ok(Some(self.placed(
            NodeKind::Index { base, index },
            elem,
            span,
            place,
        )))
    }
    pub(crate) fn array_length(&mut self, n: NodeId) -> Res<TermId> {
        let ty = self.ty(n);
        if ty.is_error() {
            return Ok(TermId::ERROR);
        }
        let ty = if ty.as_scalar().is_some_and(Scalar::is_int) || self.w.is_enum(ty).is_some() {
            ty
        } else {
            TermId::scalar(Scalar::I32)
        };
        let int = TermId::scalar(Scalar::I32);
        let mut len = self.late_constant_of(n, ty)?;
        let number = match self.w.is_enum(ty) {
            Some(e) => self.w.tag_type(e)?,
            None => ty,
        };
        let is_unsigned = number.as_scalar().is_some_and(Scalar::is_unsigned);
        let is_too_large = |n: i64| n > i32::MAX as i64 || n < 0 && is_unsigned;
        if self.w.terms.as_int(len).is_some_and(is_too_large) {
            let d = Diag::error(30034, self.span(n), "the length of an array is too large");
            self.report(d.help(text!("an array has at most {} elements", i32::MAX)));
            return Ok(TermId::ERROR);
        }
        if ty != int {
            len = self.w.terms.calc(Calc::Cast, int, &[len]);
        }
        if self.w.terms.as_int(len).is_some_and(|n| n < 0) {
            self.error(
                30025,
                self.span(n),
                "the length of an array cannot be negative",
            );
            return Ok(TermId::ERROR);
        }
        Ok(len)
    }

    // Others.

    fn tuple(&mut self, args: Range<slag_syntax::ArgId>, span: Span) -> Res<NodeId> {
        let mut items = List::new();
        for a in List::from(self.ast.args(args)) {
            items.push(self.expr(a)?);
        }
        let types = !items.is_empty()
            && items
                .iter()
                .all(|&n| matches!(self.t.nodes[n].kind, NodeKind::Type(_)));
        let mut parts = List::new();
        for n in items.iter_mut() {
            parts.push(if types {
                let t = self.as_type(*n)?;
                self.w.as_value_type(t)
            } else {
                *n = self.need_value(*n)?;
                self.natural_type(*n)?
            });
        }
        if parts.iter().any(|t| t.is_error()) {
            return Ok(self.error_node(span));
        }
        let Some(t) = self.tuple_of(&parts) else {
            return Ok(self.unsupported(
                span,
                "a tuple",
                "declare a struct with a field for each value",
            ));
        };
        if types {
            return Ok(self.node(NodeKind::Type(t), TermId::TYPE, span));
        }
        let items = self.refs(&items);
        Ok(self.node(NodeKind::Make(items), t, span))
    }
    fn special(
        &mut self,
        what: Special,
        args: Range<slag_syntax::ArgId>,
        span: Span,
    ) -> Res<NodeId> {
        let args = List::from(self.ast.args(args));
        match (what, &args[..]) {
            (Special::SizeOf, &[e, ref layout @ ..]) => {
                self.measure(Calc::SizeOf, e, layout.first().copied(), span)
            }
            (Special::AlignOf, &[e, ref layout @ ..]) => {
                self.measure(Calc::AlignOf, e, layout.first().copied(), span)
            }
            (Special::CountOf, [e]) => self.count_of(*e, span),
            (Special::First | Special::Last | Special::TrimFirst | Special::TrimLast, [e]) => {
                self.end_of(what, *e, span)
            }
            (Special::PackBranch, &[pack, empty, filled]) => {
                self.pack_branch([pack, empty, filled], span)
            }
            (
                Special::ShapeConcat
                | Special::ShapePermute
                | Special::ShapeSwap
                | Special::ShapeReduce,
                args,
            ) => self.shape_of(what, args, span),
            (Special::AddressOf, [e]) => {
                let n = self.value(*e)?;
                self.get_address(n, *e, span)
            }
            (Special::FwdDiff, [e]) => self.derivative(Derived::Forward, *e, span),
            (Special::BwdDiff, [e]) => self.derivative(Derived::Backward, *e, span),
            (Special::ApplyForBwd, [e]) => self.apply_without_call(*e, span),
            (Special::FloatAsInt, [e]) => self.float_as_int(*e, span),
            _ => Ok(self.unsupported(
                span,
                "this built-in function",
                "write out what it calculates",
            )),
        }
    }
    /// `__floatAsInt(1.0)`: the bits of a number, which count as a whole number that the program knows.
    fn float_as_int(&mut self, e: ExprId, span: Span) -> Res<NodeId> {
        let n = self.value(e)?;
        let n = self.settled(n)?;
        if self.is_error(n) {
            return Ok(self.error_node(span));
        }
        let ty = self.ty(n);
        let result = match ty.as_scalar() {
            Some(Scalar::F16) => Scalar::I16,
            Some(Scalar::F32) => Scalar::I32,
            Some(Scalar::F64) => Scalar::I64,
            _ => {
                let what = text!(
                    "'__floatAsInt' needs a 'half', 'float' or 'double', but this is '{}'",
                    self.show(ty)
                );
                let d =
                    Diag::error(30084, self.span(n), what).token(self.w.sources.first_word(span));
                self.report(d.help("convert it first, as in '__floatAsInt(float(...))'"));
                return Ok(self.error_node(span));
            }
        };
        let Some(x) = self.written_number(n)? else {
            let what = "'__floatAsInt' needs a number that is written here";
            let d = Diag::error(30085, self.span(n), what).token(self.w.sources.first_word(span));
            self.report(d.help("use 'asint' for a value that the shader calculates"));
            return Ok(self.error_node(span));
        };
        let bits = ty.as_scalar().map_or(0, |s| s.float_bits(x));
        let ty = TermId::scalar(result);
        let v = self.w.terms.value(ty, result.wrap(bits));
        Ok(self.constant_node(v, ty, span))
    }
    pub(crate) fn op(&mut self, op: Op, args: &[NodeId], ty: TermId, span: Span) -> NodeId {
        let args = self.refs(args);
        self.node(NodeKind::Op { op, data: 0, args }, ty, span)
    }
    pub(crate) fn declare_local(
        &mut self,
        name: Name,
        ty: TermId,
        span: Span,
        place: Place,
        value: Option<TermId>,
    ) -> LocalId {
        let l = self.t.locals.push(Local {
            opened: None,
            name,
            ty,
            span,
            pass: None,
            is_shared: false,
            is_precise: false,
            place,
            value,
            init: None,
        });
        self.names.push((name, Entry::Local(l)));
        if self.notes() {
            self.note_declared(l);
        }
        l
    }
}

/// Reads `xyzw` or `rgba` names, and in GLSL also `stpq`. All letters have to come from one set.
fn vector_mask(name: &str, is_glsl: bool) -> Option<Swizzle> {
    if name.is_empty() || name.len() > 4 {
        return None;
    }
    let sets = ["xyzw", "rgba", "stpq"];
    sets[..2 + is_glsl as usize].iter().find_map(|set| {
        let mut c = [0; 4];
        for (i, l) in name.chars().enumerate() {
            c[i] = set.find(l)? as u32;
        }
        Some(Swizzle::new(&c[..name.len()]))
    })
}

/// Reads `_2_0`, which names elements of a tuple.
fn part_numbers(name: &str) -> Option<List<u32>> {
    let mut out = List::new();
    for digits in name.strip_prefix('_')?.split('_') {
        if !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        out.push(digits.parse().ok()?);
    }
    Some(out)
}

/// Reads `_m00_m11` or `_11_22`, which count from zero and from one.
fn matrix_picks(name: &str, rows: u32, cols: u32) -> Option<Picks> {
    let mut out: [(u32, u32); 4] = [(0, 0); 4];
    let mut n = 0;
    let zero = name.starts_with("_m");
    let mut rest = name;
    while !rest.is_empty() {
        rest = rest.strip_prefix(if zero { "_m" } else { "_" })?;
        let mut digits = rest.chars();
        let (r, c) = (digits.next()?.to_digit(10)?, digits.next()?.to_digit(10)?);
        rest = digits.as_str();
        let (r, c) = if zero {
            (r, c)
        } else {
            (r.checked_sub(1)?, c.checked_sub(1)?)
        };
        if r >= rows || c >= cols || n == 4 {
            return None;
        }
        out[n] = (r, c);
        n += 1;
    }
    (n > 0).then(|| Picks::new(&out[..n]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn component_names() {
        assert_eq!(vector_mask("zyx", false), Some(Swizzle::new(&[2, 1, 0])));
        assert_eq!(vector_mask("ra", false), Some(Swizzle::new(&[0, 3])));
        assert_eq!(vector_mask("xg", true), None);
        assert_eq!(vector_mask("ts", false), None);
        assert_eq!(vector_mask("ts", true), Some(Swizzle::new(&[1, 0])));
        assert_eq!(vector_mask("length", true), None);
        assert_eq!(
            matrix_picks("_m01_m10", 2, 2),
            Some(Picks::new(&[(0, 1), (1, 0)]))
        );
        assert_eq!(matrix_picks("_12", 2, 2), Some(Picks::new(&[(0, 1)])));
        assert_eq!(matrix_picks("_m22", 2, 2), None);
        assert_eq!(matrix_picks("_11_m00", 2, 2), None);
    }
}
