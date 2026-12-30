//! A checked body.
//!
//! Every expression has a type here, every name is resolved, and every conversion is a node of its own.
//! The declaration may still be generic: the terms can contain its parameters.

use crate::World;
use crate::unreached::Unreached;
use slag_base::{List, Loc, Name, Range, Set, Span, Table, id};
use slag_ir::{Cap, ListId, Op, Pass, Swizzle, Sym, TermId};

id!(
    NodeId, RefId, StepId, StepRefId, LocalId, CaseId, JumpId, SetId, CandId, LabelId
);

/// What may be done with the result of an expression.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    /// It is only a value.
    Value,
    /// It is stored somewhere, but the program may not change it.
    Fixed,
    /// It can be changed.
    Var,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Node {
    pub kind: NodeKind,
    pub ty: TermId,
    pub span: Span,
    /// The token that stands for the expression in messages of later stages, such as the parenthesis of a call.
    pub at: Loc,
    pub place: Place,
    /// An integer that stands in the source as a number. It converts at a lower cost than other integers.
    ///
    /// The sign in front of it belongs to it. In parentheses it is an expression like any other.
    pub literal: bool,
    /// A vector that a cast makes of one number with another type.
    /// Upstream has a type of its own for it, for which operators choose their types in another way.
    pub from_one: bool,
    /// It makes a part of a value for which the source shows neither a constructor nor braces. Upstream overlooks what it needs.
    pub hidden: bool,
    /// A constant whose value comes from one that is declared outside of functions. Such a declaration is there to be changed.
    pub named: bool,
}

/// Up to four elements of a matrix, each as row and column.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Picks(u32);

impl Picks {
    pub fn new(elements: &[(u32, u32)]) -> Picks {
        let mut bits = elements.len() as u32;
        for (i, (r, c)) in elements.iter().enumerate() {
            bits |= (r << 2 | c) << (4 + 4 * i);
        }
        Picks(bits)
    }
    pub fn len(self) -> usize {
        (self.0 & 15) as usize
    }
    pub fn is_empty(self) -> bool {
        self.len() == 0
    }
    pub fn get(self, i: usize) -> (u32, u32) {
        let e = self.0 >> (4 + 4 * i);
        (e >> 2 & 3, e & 3)
    }
    pub fn is_distinct(self) -> bool {
        (0..self.len()).all(|i| (0..i).all(|j| self.get(i) != self.get(j)))
    }
}

/// Which part of a pack is taken.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Take {
    First,
    Last,
    WithoutFirst,
    WithoutLast,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum NodeKind {
    /// Something that was wrong and has been reported.
    Error,

    // These have no value. A finished body contains none of them.
    /// The expression names a type. Only an argument of `Op::Asm` can stay one.
    Type(TermId),
    /// A namespace or module.
    Scope(Sym),
    /// Functions or generic types with one name, from which the context has to choose.
    Overload(SetId),
    /// A name with several meanings, of which not all are functions. The place where it stands has to choose.
    Unclear(SetId),
    /// `{ ... }` before its type is known.
    List(Range<RefId>),

    Const(TermId),
    Local(LocalId),
    This,
    /// A variable outside of functions, with its arguments.
    Global(TermId),
    /// A function that is not called here.
    Func(TermId),
    Field {
        base: NodeId,
        field: Sym,
    },
    /// The part of a struct that belongs to the struct it inherits from.
    Super(NodeId),
    /// An element of a tuple, or an entry of a pack.
    Part {
        base: NodeId,
        index: u32,
    },
    /// Some elements of a tuple as a new tuple. The list has their numbers.
    Parts {
        base: NodeId,
        picks: ListId,
    },
    /// An element of an array, a component of a vector or a row of a matrix.
    Index {
        base: NodeId,
        index: NodeId,
    },
    Swizzle {
        base: NodeId,
        mask: Swizzle,
    },
    Picks {
        base: NodeId,
        picks: Picks,
    },
    /// A pack that has the value of the expression for each element of the packs that the expression uses.
    Expand(NodeId),
    /// The element of a pack or tuple for which the innermost [`NodeKind::Expand`] around is computed.
    Each(NodeId),
    /// A part of a pack or tuple.
    Take(Take, NodeId),
    /// The only element of a pack. That it has exactly one can turn out later.
    Only(NodeId),
    /// `this` comes first for functions that have it. There is one argument for each parameter, also for a pack.
    /// The parameters of the function say how each argument is passed.
    Call {
        func: TermId,
        args: Range<RefId>,
    },
    /// A property or subscript. What it does depends on whether it is read or written.
    Access {
        member: TermId,
        args: Range<RefId>,
    },
    /// The value that the declaration of `func` gives for a parameter that the call leaves out.
    DefaultArg {
        func: TermId,
        index: u32,
    },
    Op {
        op: Op,
        data: u32,
        args: Range<RefId>,
    },
    /// Numbers in the same shape.
    Cast(NodeId),
    /// The same value under another type.
    Retype(NodeId),
    /// The value of a call or subscript whose derivative the program does not ask for.
    ///
    /// A function that has a derivative keeps it all the same.
    NoDiff(NodeId),
    /// One scalar for every element of a vector or matrix.
    Splat(NodeId),
    /// An array whose length is a parameter or set by the host. The value is computed once for each element.
    Fill(NodeId),
    /// The fields, elements, rows or components in order. A pack stands for all of its elements.
    Make(Range<RefId>),
    /// Zero in every part.
    Zero,
    Deref(NodeId),
    /// The value inside of one that has an interface as its type.
    Open(NodeId),
    AddressOf {
        of: NodeId,
        /// Written as `__getAddress`. A GPU never gives the address of a variable of a function for that.
        strict: bool,
    },
    /// Where something is stored, as an instruction wants to have it. This is only an argument of `Op::Asm`.
    PlaceOf(NodeId),
    /// Only one of the two values is computed.
    Select {
        cond: NodeId,
        yes: NodeId,
        no: NodeId,
    },
    And(NodeId, NodeId),
    Or(NodeId, NodeId),
    Assign {
        place: NodeId,
        value: NodeId,
    },
    /// Reads a place once, computes `value` from [`NodeKind::Current`] and writes it back.
    /// The result is the old value for `post`, otherwise the new one.
    Update {
        place: NodeId,
        /// The other operand, which is a part of `value`.
        by: NodeId,
        value: NodeId,
        post: bool,
    },
    Current,
    Comma(NodeId, NodeId),
    /// Declares a variable inside a condition and gives its value.
    Let(LocalId, NodeId),
    /// Computes the first value once, under the name of the variable, and then the second one.
    Bind(LocalId, NodeId, NodeId),
    /// A call that can throw. An error goes to the handler, or out of the function when there is none.
    Try {
        call: NodeId,
        throws: TermId,
        to: Option<JumpId>,
    },
}

/// How often a `for` loop runs, found from its header.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Counted {
    pub times: TermId,
    /// The variable that counts. The number only holds when the body leaves it alone.
    pub by: LocalId,
    /// The `[MaxIters]` that promises more than that.
    pub spare: Option<Span>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    Expr(NodeId),
    Var {
        local: LocalId,
        init: Option<NodeId>,
    },
    Block(Range<StepRefId>),
    If {
        cond: NodeId,
        yes: StepId,
        no: Option<StepId>,
        /// What the source tells the compiler of the target, as `slag_ir::flags`. This is also in loops and `switch`.
        hint: u16,
    },
    Loop {
        id: JumpId,
        cond: Option<NodeId>,
        step: Option<NodeId>,
        body: StepId,
        /// The condition is tested after the body.
        after: bool,
        hint: u16,
        /// How often the loop runs at most, when its attributes say so.
        times: Option<TermId>,
        /// The same as its header says it.
        counted: Option<Counted>,
    },
    Switch {
        id: JumpId,
        value: NodeId,
        cases: Range<CaseId>,
        hint: u16,
    },
    Break(JumpId),
    Continue(JumpId),
    Return(Option<NodeId>),
    Discard,
    Defer(StepId),
    /// Sends an error to the handler, or out of the function when there is none.
    Throw {
        value: NodeId,
        to: Option<JumpId>,
    },
    /// Runs `handler` with the error when one comes out of `body`.
    Catch {
        id: JumpId,
        param: Option<LocalId>,
        body: StepId,
        handler: StepId,
    },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Case {
    /// Constants. The type is that of the value of the `switch`.
    pub values: Range<RefId>,
    pub default: bool,
    pub body: StepId,
}

#[derive(Clone, Copy, Debug)]
pub struct Local {
    pub name: Name,
    pub ty: TermId,
    pub span: Span,
    /// Set for parameters.
    pub pass: Option<Pass>,
    /// Set for parameters that refer to `groupshared` memory.
    pub is_shared: bool,
    /// The arithmetic that leads to the value has to stay as it is written.
    pub is_precise: bool,
    pub place: Place,
    /// The value, when it is known while compiling.
    pub value: Option<TermId>,
    /// The initial value of a constant, which it always keeps.
    pub init: Option<NodeId>,
    /// The type of what is inside, when some expression opens the box that the variable always has.
    pub opened: Option<TermId>,
}

/// One declaration that a name may mean.
#[derive(Clone, Copy, Debug)]
pub struct Cand {
    pub sym: Sym,
    /// The arguments for the parameters of everything around the declaration.
    pub outer: ListId,
    /// The proof through which an interface's member was found.
    pub proof: Option<TermId>,
    pub this: Option<NodeId>,
    /// Generic arguments that the program wrote.
    pub given: Range<RefId>,
    /// Found in an extension of a type parameter, which every other declaration beats.
    pub free: bool,
    /// How many scopes lie between the use and the declaration.
    pub distance: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Tree {
    pub nodes: Table<NodeId, Node>,
    pub refs: Table<RefId, NodeId>,
    pub steps: Table<StepId, Step>,
    /// Where the statement of each step starts.
    pub step_locs: Table<StepId, Loc>,
    pub step_refs: Table<StepRefId, StepId>,
    pub cases: Table<CaseId, Case>,
    pub locals: Table<LocalId, Local>,
    pub cands: Table<CandId, Cand>,
    pub sets: Table<SetId, Range<CandId>>,
    pub jumps: u32,
    /// What the cases stand for of those switches that are decided while the program is compiled.
    pub choices: List<Choice>,
    pub unused: List<Unused>,
    /// The variables that a statement declares together with others.
    pub grouped: Set<StepId>,
    pub labels: Table<LabelId, Label>,
}

impl Tree {
    /// The variable that an expression selects a part of.
    pub fn root_of(&self, w: &World, n: NodeId) -> NodeId {
        let mut n = n;
        loop {
            n = match self.nodes[n].kind {
                NodeKind::Field { base, .. } if w.is_class(self.nodes[base].ty) => return n,
                NodeKind::Field { base, .. }
                | NodeKind::Index { base, .. }
                | NodeKind::Swizzle { base, .. }
                | NodeKind::Picks { base, .. }
                | NodeKind::Super(base)
                | NodeKind::Part { base, .. }
                | NodeKind::Parts { base, .. }
                | NodeKind::Retype(base)
                | NodeKind::Deref(base) => base,
                _ => return n,
            };
        }
    }
}

/// Something that is named in the source and never runs. The code still needs what it needs.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Unused {
    /// A constant, where its value stands in the tree instead.
    Constant(TermId, Span),
    /// A value through which a static member is named.
    Value(NodeId),
    /// A `static` variable that the function declares, for its first value.
    Start {
        var: Sym,
        /// The same statement declares no other variable.
        is_alone: bool,
    },
}

/// A `__target_switch` or `__stage_switch`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Choice {
    /// That of its [`Step::Switch`].
    pub id: JumpId,
    pub by_stage: bool,
    pub span: Span,
    pub labels: Range<LabelId>,
}

/// One target or stage for which a case is meant.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Label {
    /// `None` for `default`.
    pub cap: Option<Cap>,
    /// The name in the source, which can stand for several targets.
    pub written: Option<Cap>,
    pub span: Span,
    /// Which case of the switch it is.
    pub case: u32,
}

impl Tree {
    pub fn args(&self, r: Range<RefId>) -> &[NodeId] {
        self.refs.slice(r)
    }
    pub fn cands(&self, s: SetId) -> &[Cand] {
        self.cands.slice(self.sets[s])
    }
    /// The expressions of which an expression is made, in the order in which they are written.
    pub(crate) fn operands(&self, n: NodeId) -> impl DoubleEndedIterator<Item = NodeId> + '_ {
        let none: &[NodeId] = &[];
        let (few, many) = match self.nodes[n].kind {
            NodeKind::Error
            | NodeKind::Type(_)
            | NodeKind::Scope(_)
            | NodeKind::Overload(_)
            | NodeKind::Unclear(_)
            | NodeKind::Const(_)
            | NodeKind::Local(_)
            | NodeKind::This
            | NodeKind::Global(_)
            | NodeKind::Func(_)
            | NodeKind::DefaultArg { .. }
            | NodeKind::Zero
            | NodeKind::Current => ([None; 3], none),
            NodeKind::Call { args, .. }
            | NodeKind::Access { args, .. }
            | NodeKind::Op { args, .. }
            | NodeKind::Make(args)
            | NodeKind::List(args) => ([None; 3], self.args(args)),
            NodeKind::Field { base: a, .. }
            | NodeKind::Super(a)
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
            | NodeKind::NoDiff(a)
            | NodeKind::Splat(a)
            | NodeKind::Fill(a)
            | NodeKind::Deref(a)
            | NodeKind::Let(_, a)
            | NodeKind::AddressOf { of: a, .. }
            | NodeKind::PlaceOf(a)
            | NodeKind::Try { call: a, .. } => ([Some(a), None, None], none),
            NodeKind::Index { base: a, index: b }
            | NodeKind::And(a, b)
            | NodeKind::Or(a, b)
            | NodeKind::Assign { place: a, value: b }
            | NodeKind::Update {
                place: a, value: b, ..
            }
            | NodeKind::Comma(a, b)
            | NodeKind::Bind(_, a, b) => ([Some(a), Some(b), None], none),
            NodeKind::Select { cond, yes, no } => ([Some(cond), Some(yes), Some(no)], none),
        };
        few.into_iter().flatten().chain(many.iter().copied())
    }
    pub fn bytes(&self) -> usize {
        let Tree {
            nodes,
            refs,
            steps,
            step_locs,
            step_refs,
            cases,
            locals,
            cands,
            sets,
            jumps: _,
            choices,
            unused,
            grouped,
            labels,
        } = self;
        nodes.bytes()
            + refs.bytes()
            + steps.bytes()
            + step_locs.bytes()
            + step_refs.bytes()
            + cases.bytes()
            + locals.bytes()
            + cands.bytes()
            + sets.bytes()
            + choices.bytes()
            + unused.bytes()
            + grouped.bytes()
            + labels.bytes()
    }
}

/// What the checker makes of the body of a function, or of an initial value.
#[derive(Clone, Debug, Default)]
pub struct Checked {
    pub tree: Tree,
    /// The parameters, in order.
    pub params: Range<LocalId>,
    /// The statements of a function.
    pub root: Option<StepId>,
    /// The expression, for an initial value.
    pub value: Option<NodeId>,
    /// The statements that never run. Whoever lowers the body reports them, because it is checked more often than that.
    pub unreached: List<Unreached>,
}

impl Checked {
    pub fn bytes(&self) -> usize {
        let Checked {
            tree,
            params: _,
            root: _,
            value: _,
            unreached,
        } = self;
        tree.bytes() + unreached.bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_keep_rows_and_columns() {
        let p = Picks::new(&[(0, 3), (2, 1), (3, 3)]);
        assert_eq!(p.len(), 3);
        assert_eq!((p.get(0), p.get(1), p.get(2)), ((0, 3), (2, 1), (3, 3)));
        assert!(p.is_distinct());
        assert!(!Picks::new(&[(1, 1), (1, 1)]).is_distinct());
    }
}
