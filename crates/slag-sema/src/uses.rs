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
    /// Upstream does not look at this code when it adds up needs. See `overlooked.rs`.
    pub is_hidden: bool,
}

impl Use {
    pub fn new(what: What, span: Span) -> Use {
        Use {
            what,
            span,
            is_hidden: false,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum What {
    /// A function, type, variable or interface.
    Decl(Sym),
    /// A requirement for which the interface has a body. Which body runs is known only for a type.
    Asked(Sym),
    /// The value that a function declares for one of its parameters, or a struct for a field.
    Default(Sym, u32),
    /// What a constructor gives a field or the base of its struct before its body runs, or the first value of a `static` variable in a function.
    Start(Sym),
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

/// What a checked body uses, each thing once with the first place. A generic function of the program has two places if there are two.
pub(crate) fn uses_of(w: &World, checked: &Checked) -> List<Use> {
    let mut c = Collector {
        w,
        t: &checked.tree,
        seen: Seen::default(),
        is_hidden: false,
        out: List::new(),
    };
    for &u in checked.tree.unused.iter() {
        match u {
            Unused::Constant(t, span) => c.member(t, span),
            Unused::Value(n) => c.node(n),
            Unused::Start { var, is_alone } => {
                c.is_hidden = !is_alone;
                c.add(What::Start(var), w.syms[var].span);
                c.is_hidden = false;
            }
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
        seen: Seen::default(),
        is_hidden: false,
        out: List::new(),
    };
    c.term(t, span);
    c.out
}

/// Something that a walk over an expression has not looked at yet.
enum Todo {
    Node(NodeId),
    /// An expression that upstream does not look at.
    Hidden(NodeId),
    /// Behind this it looks again.
    Shown,
    Type(TermId, Span),
}

/// What has been used before.
#[derive(Default)]
struct Seen {
    all: Set<TermId>,
    /// What only hidden code has used.
    hidden: Set<TermId>,
    /// The generic functions of the program that have been used twice. See `overlooked.rs` for why this matters.
    again: Set<TermId>,
    /// The structs whose values are made, and whether hidden code does that.
    made: Set<(Sym, bool)>,
}

struct Collector<'a> {
    w: &'a World,
    t: &'a Tree,
    seen: Seen,
    /// Upstream does not look at the code that is being read.
    is_hidden: bool,
    out: List<Use>,
}

impl Collector<'_> {
    fn add(&mut self, mut what: What, span: Span) {
        if let What::Decl(s) = what
            && let Some(&by) = self.w.needy.get(&s)
        {
            self.out.push(Use {
                what: What::Decl(by),
                span,
                is_hidden: self.is_hidden,
            });
        }
        // A derivative does what its function does.
        while let What::Decl(s) = what
            && let Some((_, f)) = self.w.origin(s)
        {
            what = What::Decl(f);
        }
        self.out.push(Use {
            what,
            span,
            is_hidden: self.is_hidden,
        });
    }
    /// Whether something is used for the first time. What only hidden code has used counts once more where upstream looks.
    fn is_new(&mut self, t: TermId) -> bool {
        match self.is_hidden {
            true => !self.seen.all.contains(&t) && self.seen.hidden.insert(t),
            false => self.seen.all.insert(t),
        }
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
            if t.0 < TermId::SCALARS || !self.is_new(t) {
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
                // A proof is about a type that may be named nowhere else, as an associated type of an argument.
                if self.w.kind(sym) == Kind::Base
                    && let Some(owner) = self.w.owner(sym)
                    && !self.w.has(owner, flag::HAS_GENERICS)
                {
                    self.add(What::Decl(owner), span);
                }
            }
            open.extend(self.w.terms.parts(term));
        }
    }
    /// A function or variable, with its arguments.
    fn member(&mut self, t: TermId, span: Span) {
        let term = self.w.terms.get(t);
        let (Term::Ref { sym, args } | Term::Proj { req: sym, args, .. }) = term else {
            return self.term(t, span);
        };
        let is_asked = matches!(term, Term::Proj { .. }) && self.w.has_default_body(sym);
        if self.is_new(t) {
            self.add(
                match is_asked {
                    true => What::Asked(sym),
                    false => What::Decl(sym),
                },
                span,
            );
            for part in self.w.terms.parts(term).collect::<List<_>>() {
                self.term(part, span);
            }
        } else if !self.w.has(sym, flag::LIBRARY)
            && !self.w.terms.list(args).is_empty()
            && !is_asked
            && self.seen.again.insert(t)
        {
            self.add(What::Decl(sym), span);
        }
    }
    /// A value that is made without a constructor. It counts like a call of the constructor that takes a value for each field.
    ///
    /// So the type counts even with arguments of its own, and the types of its fields count, but not those of their fields.
    fn made(&mut self, ty: TermId, span: Span) {
        if let Some((s, _)) = self.w.head_read(ty)
            && self.seen.made.insert((s, self.is_hidden))
        {
            if self.w.has(s, flag::HAS_GENERICS) {
                self.add(What::Decl(s), span);
            }
            if self.w.kind(s) == Kind::Struct && !self.w.has(s, flag::LIBRARY) {
                for t in self.w.types_of_parts(s) {
                    self.term(t, span);
                }
            }
        }
        self.term(ty, span);
    }
    /// The expression and everything inside of it, in the order in which it is written. Long sums nest deeply, so this is a loop.
    fn node(&mut self, n: NodeId) {
        let mut open = List::from([Todo::Node(n)]);
        while let Some(todo) = open.pop() {
            match todo {
                Todo::Node(n) => self.one(n, &mut open),
                Todo::Hidden(n) => {
                    if !self.is_hidden {
                        self.is_hidden = true;
                        open.push(Todo::Shown);
                    }
                    self.one(n, &mut open);
                }
                Todo::Shown => self.is_hidden = false,
                Todo::Type(ty, span) => self.term(ty, span),
            }
        }
    }
    /// An expression without its operands, which are added to `open`, the last one first.
    fn one(&mut self, n: NodeId, open: &mut List<Todo>) {
        let t = self.t;
        let Node {
            kind,
            ty,
            span,
            hidden,
            ..
        } = t.nodes[n];
        let around = self.is_hidden;
        self.is_hidden |= hidden;
        if let NodeKind::Field { .. } = kind {
            open.push(Todo::Type(ty, span));
        }
        // Upstream has no code that goes through the values of a pack.
        let is_pack = matches!(kind, NodeKind::Expand(_))
            || matches!(kind, NodeKind::Make(_)) && self.w.terms.is_pack_type(ty);
        open.extend(t.operands(n).rev().map(|part| match is_pack {
            true => Todo::Hidden(part),
            false => Todo::Node(part),
        }));
        match kind {
            NodeKind::Local(_) => self.term(ty, span),
            NodeKind::Global(t) | NodeKind::Func(t) => {
                self.member(t, span);
                self.term(ty, span);
            }
            NodeKind::Call { func, args } => {
                // `T(x)` converts `x`, just as `T t = x` does, so both have the place of the value. `new T(x)` converts nothing.
                let place = match (self.w.terms.get(func), t.args(args)) {
                    (Term::Ref { sym, .. }, &[value])
                        if self.w.kind(sym) == Kind::Ctor && !self.w.is_class(ty) =>
                    {
                        t.nodes[value].span
                    }
                    _ => span,
                };
                self.member(func, place);
                self.term(ty, span);
            }
            NodeKind::Access { member, .. } => {
                self.member(member, span);
                self.term(ty, span);
            }
            NodeKind::DefaultArg { func, index } => {
                if let Term::Ref { sym, .. } | Term::Proj { req: sym, .. } = self.w.terms.get(func)
                {
                    self.is_hidden = true;
                    self.add(What::Default(sym, index), span);
                }
            }
            NodeKind::AddressOf { strict, .. } => match strict {
                true => self.word("__getAddress", "cpp_cuda_metal_spirv_llvm", span),
                false => self.word("&", "cpp_cuda_spirv_llvm", span),
            },
            NodeKind::Zero | NodeKind::Make(_) | NodeKind::Fill(_) => self.made(ty, span),
            _ => {}
        }
        self.is_hidden = around;
    }
    fn step(&mut self, s: StepId) {
        let t = self.t;
        if !self.is_hidden && t.grouped.contains(&s) {
            self.is_hidden = true;
            self.step(s);
            self.is_hidden = false;
            return;
        }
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
            Step::If { cond, yes, no, .. } => {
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
            Step::Switch {
                id, value, cases, ..
            } => {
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
            Step::Defer(body) => self.step(body),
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
