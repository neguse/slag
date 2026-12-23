//! Collects what a checked body uses that can need capabilities.

use crate::tree::*;
use crate::world::*;
use slag_base::{List, Loc, Set, Shared, Span};
use slag_ir::{Cap, Sym, Term, TermId};

/// One reason why a function needs something from its target.
#[derive(Clone, Debug)]
pub(crate) struct Use {
    pub what: What,
    /// The expression or statement.
    pub span: Span,
}

#[derive(Clone, Debug)]
pub(crate) enum What {
    /// A function, type, variable or interface.
    Decl(Sym),
    /// The value that a function declares for one of its parameters, or a struct for a field.
    Default(Sym, u32),
    /// Something of the language itself, with its name for messages.
    Word(&'static str, Cap),
    Choice(Shared<Cases>),
}

/// A `__target_switch` or `__stage_switch`.
#[derive(Clone, Debug)]
pub(crate) struct Cases {
    pub by_stage: bool,
    pub labels: List<Label>,
    /// The code of each case, with the place where it starts.
    pub bodies: List<(Loc, List<Use>)>,
}

/// What a checked body uses, each thing once with the first place.
pub(crate) fn uses_of(w: &World, checked: &Checked) -> List<Use> {
    let mut c = Collector {
        w,
        t: &checked.tree,
        seen: Set::new(),
        made: Set::new(),
        out: List::new(),
    };
    for &u in checked.tree.unused.iter() {
        match u {
            Unused::Constant(t, span) => c.member(t, span),
            Unused::Value(n) => c.node(n),
        }
    }
    if let Some(s) = checked.root {
        c.step(s);
    }
    if let Some(n) = checked.value {
        c.node(n);
    }
    c.out
}

/// The declarations in a type that can need something.
pub(crate) fn uses_of_type(w: &World, t: TermId, span: Span) -> List<Use> {
    let mut c = Collector {
        w,
        t: &Tree::default(),
        seen: Set::new(),
        made: Set::new(),
        out: List::new(),
    };
    c.term(t, span);
    c.out
}

/// Something that a walk over an expression has not looked at yet.
enum Todo {
    Node(NodeId),
    Type(TermId, Span),
}

struct Collector<'a> {
    w: &'a World,
    t: &'a Tree,
    seen: Set<TermId>,
    /// The structs with arguments of their own whose values are made.
    made: Set<Sym>,
    out: List<Use>,
}

impl Collector<'_> {
    fn add(&mut self, what: What, span: Span) {
        self.out.push(Use { what, span });
    }
    fn word(&mut self, word: &'static str, cap: &str, span: Span) {
        if let Some(cap) = Cap::find(cap) {
            self.add(What::Word(word, cap), span);
        }
    }
    /// The declarations in a type or a proof.
    ///
    /// A type with arguments of its own is not counted, but its arguments are.
    /// What its members need is known when they are used, because each of them has the needs of its type.
    fn term(&mut self, t: TermId, span: Span) {
        let mut open = List::from([t]);
        while let Some(t) = open.pop() {
            if t.0 < TermId::SCALARS || !self.seen.insert(t) {
                continue;
            }
            let term = self.w.terms.get(t);
            if let Term::Ref { sym, .. } = term {
                let counts = match self.w.kind(sym) {
                    Kind::Struct | Kind::Class | Kind::Enum | Kind::Interface => {
                        !self.w.has(sym, flag::HAS_GENERICS)
                    }
                    Kind::Base => true,
                    _ => false,
                };
                if counts {
                    self.add(What::Decl(sym), span);
                }
            }
            open.extend(self.w.terms.parts(term));
        }
    }
    /// A function or variable, with its arguments.
    fn member(&mut self, t: TermId, span: Span) {
        let term = self.w.terms.get(t);
        let (Term::Ref { sym, .. } | Term::Proj { req: sym, .. }) = term else {
            return self.term(t, span);
        };
        if self.seen.insert(t) {
            self.add(What::Decl(sym), span);
            for part in self.w.terms.parts(term).collect::<List<_>>() {
                self.term(part, span);
            }
        }
    }
    /// A value that is made without a constructor. Its type counts even with arguments of its own, as a constructor of it would.
    fn made(&mut self, ty: TermId, span: Span) {
        if let Some((s, _)) = self.w.head_read(ty)
            && self.w.has(s, flag::HAS_GENERICS)
            && self.made.insert(s)
        {
            self.add(What::Decl(s), span);
        }
        self.term(ty, span);
    }
    /// The expression and everything inside of it, in the order in which it is written. Long sums nest deeply, so this is a loop.
    fn node(&mut self, n: NodeId) {
        let mut open = List::from([Todo::Node(n)]);
        while let Some(todo) = open.pop() {
            match todo {
                Todo::Node(n) => self.one(n, &mut open),
                Todo::Type(ty, span) => self.term(ty, span),
            }
        }
    }
    /// An expression without its operands, which are added to `open`, the last one first.
    fn one(&mut self, n: NodeId, open: &mut List<Todo>) {
        let Node { kind, ty, span, .. } = self.t.nodes[n];
        let t = self.t;
        let mut later = |parts: &[NodeId]| open.extend(parts.iter().rev().map(|&n| Todo::Node(n)));
        match kind {
            NodeKind::Error
            | NodeKind::Type(_)
            | NodeKind::Scope(_)
            | NodeKind::Overload(_)
            | NodeKind::Const(_)
            | NodeKind::This
            | NodeKind::Current => {}
            NodeKind::Local(_) => self.term(ty, span),
            NodeKind::Global(t) | NodeKind::Func(t) => {
                self.member(t, span);
                self.term(ty, span);
            }
            NodeKind::Call { func, args } => {
                later(t.args(args));
                // `T(x)` converts `x`, just as `T t = x` does, so both have the place of the value.
                let place = match (self.w.terms.get(func), t.args(args)) {
                    (Term::Ref { sym, .. }, &[value]) if self.w.kind(sym) == Kind::Ctor => {
                        t.nodes[value].span
                    }
                    _ => span,
                };
                self.member(func, place);
                self.term(ty, span);
            }
            NodeKind::Access { member, args } => {
                later(t.args(args));
                self.member(member, span);
                self.term(ty, span);
            }
            NodeKind::DefaultArg { func, index } => {
                if let Term::Ref { sym, .. } | Term::Proj { req: sym, .. } = self.w.terms.get(func)
                {
                    self.add(What::Default(sym, index), span);
                }
            }
            NodeKind::Field { base, .. } => {
                open.extend([Todo::Type(ty, span), Todo::Node(base)]);
            }
            NodeKind::AddressOf { of, strict } => {
                later(&[of]);
                match strict {
                    true => self.word("__getAddress", "cpp_cuda_metal_spirv_llvm", span),
                    false => self.word("&", "cpp_cuda_spirv_llvm", span),
                }
            }
            NodeKind::Super(a)
            | NodeKind::Part { base: a, .. }
            | NodeKind::Parts { base: a, .. }
            | NodeKind::Swizzle { base: a, .. }
            | NodeKind::Picks { base: a, .. }
            | NodeKind::Cast(a)
            | NodeKind::Retype(a)
            | NodeKind::Open(a)
            | NodeKind::Expand(a)
            | NodeKind::Each(a)
            | NodeKind::Only(a)
            | NodeKind::Take(_, a)
            | NodeKind::Splat(a)
            | NodeKind::Deref(a)
            | NodeKind::Let(_, a)
            | NodeKind::Try { call: a, .. } => later(&[a]),
            NodeKind::Index { base: a, index: b }
            | NodeKind::And(a, b)
            | NodeKind::Or(a, b)
            | NodeKind::Assign { place: a, value: b }
            | NodeKind::Update {
                place: a, value: b, ..
            }
            | NodeKind::Comma(a, b)
            | NodeKind::Bind(_, a, b) => later(&[a, b]),
            NodeKind::Select { cond, yes, no } => later(&[cond, yes, no]),
            NodeKind::Zero => self.made(ty, span),
            NodeKind::Make(args) => {
                later(t.args(args));
                self.made(ty, span);
            }
            NodeKind::Op { args, .. } | NodeKind::List(args) => later(t.args(args)),
        }
    }
    fn step(&mut self, s: StepId) {
        let t = self.t;
        match t.steps[s] {
            Step::Expr(n) | Step::Return(Some(n)) | Step::Throw { value: n, .. } => self.node(n),
            Step::Var { local, init } => {
                let v = t.locals[local];
                self.term(v.ty, v.span);
                if let Some(n) = init {
                    self.node(n);
                }
            }
            Step::Block(steps) => {
                for &s in t.step_refs.slice(steps) {
                    self.step(s);
                }
            }
            Step::If { cond, yes, no } => {
                self.node(cond);
                self.step(yes);
                if let Some(s) = no {
                    self.step(s);
                }
            }
            Step::Loop {
                cond, step, body, ..
            } => {
                for n in [cond, step].into_iter().flatten() {
                    self.node(n);
                }
                self.step(body);
            }
            Step::Switch { id, value, cases } => {
                let choice = t.choices.iter().find(|c| c.id == id);
                let Some(c) = choice else {
                    self.node(value);
                    for c in t.cases.slice(cases) {
                        self.step(c.body);
                    }
                    return;
                };
                let mut bodies = List::new();
                for case in t.cases.slice(cases) {
                    // Another case may use the same for the first time in another way.
                    let seen = core::mem::take(&mut self.seen);
                    let out = core::mem::take(&mut self.out);
                    self.step(case.body);
                    self.seen = seen;
                    let own = core::mem::replace(&mut self.out, out);
                    bodies.push((t.step_locs[case.body], own));
                }
                let cases = Cases {
                    by_stage: c.by_stage,
                    labels: List::from(t.labels.slice(c.labels)),
                    bodies,
                };
                self.add(What::Choice(Shared::new(cases)), c.span);
            }
            Step::Labeled { body, .. } | Step::Defer(body) => self.step(body),
            Step::Catch { body, handler, .. } => {
                self.step(body);
                self.step(handler);
            }
            Step::Discard => {
                let word = "discard";
                let at = Span::at(t.step_locs[s], word.len());
                self.word(word, "fragment", at);
            }
            Step::Break(_) | Step::Continue(_) | Step::Return(None) => {}
        }
    }
}
