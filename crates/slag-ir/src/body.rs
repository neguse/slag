//! Function bodies: instructions in nested regions.
//!
//! A region is a list of instructions that ends with a jump, a return or `unreachable`.
//! There is no `goto` and no phi. A value that differs between two ways of reaching a point is passed by the jump.
//! Values made inside a region cannot be used outside it, except that the second region of a loop sees the parameters of the first.
//!
//! A finished body is not changed. A pass reads one body and builds another, so there are no use lists to keep up to date.

use crate::op::{Level, Op, Sample};
use core::fmt::Debug;
use core::hash::Hash;
use slag_base::{Id, List, Loc, Map, Name, Range, Set, Table, id};

id!(ValueId, InstId, RegionId, OrderId, ArgId, CaseId);

/// Which of the three forms of the IR something belongs to.
///
/// The forms share instructions and regions, but refer to types, constants and functions in different ways.
/// Keeping them apart in the type system means that a pass cannot be given a module that is not ready for it.
pub trait Phase: Copy + Clone + Debug + Default + PartialEq + Eq + 'static {
    type Ty: Id + Hash + PartialEq;
    type Const: Id + Hash;
    type Callee: Id;
    const NAME: &'static str;
}

/// An operand: a value or a constant.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Val(u32);

const CONST: u32 = 1 << 31;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Operand<C> {
    Value(ValueId),
    Const(C),
}

impl Val {
    #[inline]
    pub fn value(id: ValueId) -> Val {
        Val(id.0)
    }
    #[inline]
    pub fn constant<C: Id>(id: C) -> Val {
        Val(id.index() as u32 | CONST)
    }
    pub fn is_const(self) -> bool {
        self.0 & CONST != 0
    }
    pub fn as_value(self) -> Option<ValueId> {
        (!self.is_const()).then_some(ValueId(self.0))
    }
    /// The constant, whose kind of id is the caller's to know from the phase of the body.
    pub fn as_const<C: Id>(self) -> Option<C> {
        self.is_const().then(|| C::new((self.0 & !CONST) as usize))
    }
    pub fn operand<C: Id>(self) -> Operand<C> {
        match self.as_const() {
            Some(c) => Operand::Const(c),
            None => Operand::Value(ValueId(self.0)),
        }
    }
}

impl Debug for Val {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let kind = if self.is_const() { "const" } else { "value" };
        write!(f, "{kind}#{}", self.0 & !CONST)
    }
}

/// Hints and promises written in the source. Which bits are used depends on the instruction.
pub mod flags {
    /// `if` and `switch`: keep the jump.
    pub const BRANCH: u16 = 1;
    /// `if` and `switch`: compute both sides.
    pub const FLATTEN: u16 = 2;
    /// `loop`: the compiler of the target should write out the rounds.
    pub const UNROLL: u16 = 1;
    /// `loop`: do not unroll.
    pub const KEEP_LOOP: u16 = 2;
    /// `loop`: the passes have to write out the rounds, and failing to do it is an error.
    /// `data` is how many rounds may begin, or 0 when the source does not say. The last of them may only find out that the loop is over.
    ///
    /// In generic code `data` is the term for how often a loop runs at most, or 0, whatever the flags are.
    pub const FORCE_UNROLL: u16 = 4;
    /// `loop`, in generic code: `data` is the number that the source gives for [`FORCE_UNROLL`].
    pub const COUNTED: u16 = 8;
    /// Instructions of [`crate::Op::is_arithmetic`]: do not fuse or reorder.
    pub const PRECISE: u16 = 1;
    /// Generic code: the result counts as constant when a derivative is taken, whatever the instruction or the function that it calls is.
    pub const NO_DIFF: u16 = 1 << 15;
    /// Generic code: the instruction stands for a function of the library that has no derivative, so none goes through it.
    pub const FLAT: u16 = 1 << 14;
    /// Generic code: the source has `no_diff` in front of what the instruction or call does.
    /// It says that the derivative of a function without one may get lost. A function that has one keeps it.
    pub const ON_PURPOSE: u16 = 1 << 13;
    /// Memory: other threads can see the access.
    pub const COHERENT: u16 = 1;
    /// `store`, in a program before its passes: all arithmetic that leads to the value has to be [`PRECISE`].
    pub const EXACT: u16 = 2;
    /// `store`, in a program before its passes: it gives a variable outside of functions the value of its declaration, before the shader starts.
    pub const INITIAL: u16 = 4;
    /// `tex_store`, for the interpreter and in a program before its passes: the source names only some components, and the others have to stay as they are.
    pub const PART: u16 = 2;
    /// `unreachable`, in generic code: the source ends the function here without the value that it has to return.
    pub const NO_RETURN: u16 = 1;
    /// `var`: a debugger shows it as the variable of the source that has its name. The place of the instruction is that of the declaration.
    pub const SHOWN: u16 = 1;
    /// `var`, in generic code from which derivatives are made: it holds zeros until the program stores something.
    pub const ZEROED: u16 = 2;
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Inst {
    pub op: Op,
    pub flags: u16,
    /// A field number, a jump target or another number that the instruction defines.
    pub data: u32,
    pub args: Range<ArgId>,
    pub results: Range<ValueId>,
    pub regions: Range<RegionId>,
    /// Where the source asked for this. Code from the core library has the place of the call.
    pub loc: Loc,
}

impl Inst {
    /// Whether no compiler may fuse or reorder this arithmetic.
    pub fn is_precise(&self) -> bool {
        self.op.is_arithmetic() && self.flags & flags::PRECISE != 0
    }
    /// Whether it computes derivatives, for which the hardware compares neighbouring threads.
    pub fn has_slopes(&self) -> bool {
        match self.op {
            Op::Ddx | Op::Ddy | Op::Fwidth | Op::TexLod => true,
            Op::TexSample => matches!(
                Sample::from_bits(self.data).level,
                Level::Implicit | Level::Bias
            ),
            _ => false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Region {
    pub params: Range<ValueId>,
    pub insts: Range<OrderId>,
}

/// The values that select one region of a `switch`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Case {
    pub values: Range<ArgId>,
    pub default: bool,
}

#[derive(Clone, Debug)]
pub struct Body<P: Phase> {
    /// The type of every value.
    pub values: Table<ValueId, P::Ty>,
    pub insts: Table<InstId, Inst>,
    pub regions: Table<RegionId, Region>,
    /// The instructions of the regions. Each region owns one run.
    pub order: Table<OrderId, InstId>,
    pub args: Table<ArgId, Val>,
    pub cases: Table<CaseId, Case>,
    /// Names of source variables, for readable output.
    pub names: Map<ValueId, Name>,
    /// The outermost region. Its parameters are those of the function.
    pub root: RegionId,
}

impl<P: Phase> Body<P> {
    pub fn args(&self, inst: InstId) -> &[Val] {
        self.args.slice(self.insts[inst].args)
    }
    /// The only result of an instruction.
    pub fn result(&self, inst: InstId) -> Option<ValueId> {
        self.insts[inst].results.first()
    }
    pub fn insts_of(&self, region: RegionId) -> &[InstId] {
        self.order.slice(self.regions[region].insts)
    }
    pub fn params(&self) -> Range<ValueId> {
        self.regions[self.root].params
    }
    pub fn terminator(&self, region: RegionId) -> Option<InstId> {
        self.insts_of(region).last().copied()
    }
    pub fn cases_of(&self, inst: InstId) -> &[Case] {
        let i = &self.insts[inst];
        self.cases
            .slice(Range::new(i.data, i.data + i.regions.len() as u32))
    }
    /// How often each value is used as an operand.
    pub fn use_counts(&self) -> Table<ValueId, u32> {
        let mut n = Table::new();
        n.resize(self.values.len(), 0);
        for &r in self.order.as_slice() {
            for v in self.args(r).iter().filter_map(|a| a.as_value()) {
                n[v] += 1;
            }
        }
        n
    }
    /// The instruction that makes each value. Region parameters have none.
    pub fn definitions(&self) -> Table<ValueId, Option<InstId>> {
        let mut d = Table::new();
        d.resize(self.values.len(), None);
        for &i in self.order.as_slice() {
            for v in self.insts[i].results.iter() {
                d[v] = Some(i);
            }
        }
        d
    }
    /// The loops that something repeats. The second region of any other one never runs.
    pub fn repeated(&self) -> Set<InstId> {
        let mut found = Set::new();
        for &i in self.order.as_slice() {
            let inst = &self.insts[i];
            if inst.op == Op::Continue {
                found.insert(InstId(inst.data));
            }
        }
        found
    }
    /// All instructions in the order in which they are written, those of nested regions after the one that contains them.
    ///
    /// A value is defined before its uses in this order, which is not true for the order of the tables.
    pub fn walk(&self) -> List<InstId> {
        let mut out = List::with_capacity(self.order.len());
        self.walk_from(self.root, |id| out.push(id));
        out
    }
    /// Shows all instructions of one region in this order.
    pub fn walk_from(&self, region: RegionId, mut show: impl FnMut(InstId)) {
        let mut open: List<Range<OrderId>> = List::from([self.regions[region].insts]);
        while let Some(top) = open.last_mut() {
            if top.is_empty() {
                open.pop();
                continue;
            }
            let id = self.order[top.at(0)];
            top.start += 1;
            show(id);
            for r in self.insts[id].regions.iter().rev() {
                open.push(self.regions[r].insts);
            }
        }
    }
    /// How many constructs contain each other at the deepest place.
    pub fn depth(&self) -> usize {
        let mut deepest = 0;
        let mut open: List<(RegionId, usize)> = List::from([(self.root, 0)]);
        while let Some((r, depth)) = open.pop() {
            deepest = deepest.max(depth);
            for &i in self.insts_of(r) {
                for r in self.insts[i].regions.iter() {
                    open.push((r, depth + 1));
                }
            }
        }
        deepest
    }
    pub fn bytes(&self) -> usize {
        let Body {
            values,
            insts,
            regions,
            order,
            args,
            cases,
            names,
            root: _,
        } = self;
        values.bytes()
            + insts.bytes()
            + regions.bytes()
            + order.bytes()
            + args.bytes()
            + cases.bytes()
            + names.bytes()
    }
}

struct Open {
    region: RegionId,
    insts: List<InstId>,
    ended: bool,
}

/// Builds a body from front to back.
///
/// After a region has ended, further instructions are dropped: they could never run.
pub struct Builder<P: Phase> {
    body: Body<P>,
    open: List<Open>,
    /// The instruction that makes each value. Parameters of regions have none.
    defs: Table<ValueId, Option<InstId>>,
    /// How many `break`s leave each instruction.
    exits: Map<InstId, u32>,
    /// The place that new instructions get.
    pub loc: Loc,
    pub flags: u16,
    /// Gives [`flags::PRECISE`] to all new arithmetic.
    precise: bool,
}

impl<P: Phase> Builder<P> {
    pub fn new(params: &[P::Ty]) -> Self {
        let mut b = Builder {
            body: Body {
                values: Table::new(),
                insts: Table::new(),
                regions: Table::new(),
                order: Table::new(),
                args: Table::new(),
                cases: Table::new(),
                names: Map::new(),
                root: RegionId(0),
            },
            open: List::new(),
            defs: Table::new(),
            exits: Map::new(),
            loc: Loc::NONE,
            flags: 0,
            precise: false,
        };
        let root = b.body.regions.push(Region::default());
        b.open_region(root, params);
        b
    }
    pub fn body(&self) -> &Body<P> {
        &self.body
    }
    pub fn ty(&self, v: ValueId) -> P::Ty {
        self.body.values[v]
    }
    pub fn param(&self, i: usize) -> Val {
        Val::value(self.body.regions[self.body.root].params.at(i))
    }
    /// The instruction that made an operand, for passes that look at how a value came about.
    pub fn def(&self, v: Val) -> Option<InstId> {
        self.defs.get(v.as_value()?).copied().flatten()
    }
    fn made(&mut self, by: InstId) {
        self.defs.resize(self.body.values.len(), None);
        for v in self.body.insts[by].results.iter() {
            self.defs[v] = Some(by);
        }
    }
    /// How many regions are open, the outermost included.
    pub fn depth(&self) -> usize {
        self.open.len()
    }
    /// The region that gets the next instruction.
    pub fn region(&self) -> RegionId {
        self.open.last().map_or(self.body.root, |o| o.region)
    }
    /// Whether values that were made in a region can be used here.
    pub fn is_open(&self, region: RegionId) -> bool {
        self.open.iter().any(|o| o.region == region)
    }
    /// Whether the current region already has its last instruction.
    pub fn ended(&self) -> bool {
        self.open.last().is_none_or(|o| o.ended)
    }
    pub fn name(&mut self, v: Val, name: Name) {
        if let Some(v) = v.as_value()
            && !name.is_none()
        {
            self.body.names.insert(v, name);
        }
    }
    fn push(&mut self, inst: Inst) -> InstId {
        let id = self.body.insts.push(inst);
        let ends = inst.op.is_terminator();
        if let Some(o) = self.open.last_mut()
            && !o.ended
        {
            o.insts.push(id);
            o.ended = ends;
            if inst.op == Op::Break {
                *self.exits.get_or_insert_with(InstId(inst.data), || 0) += 1;
            }
        }
        self.made(id);
        id
    }
    /// Appends an instruction without regions.
    pub fn emit(&mut self, op: Op, data: u32, args: &[Val], results: &[P::Ty]) -> InstId {
        debug_assert!(!op.has_regions());
        let args = self.body.args.extend(args.iter().copied());
        let results = self.body.values.extend(results.iter().copied());
        let (mut flags, loc) = (self.flags, self.loc);
        if self.precise && op.is_arithmetic() {
            flags |= flags::PRECISE;
        }
        self.push(Inst {
            op,
            flags,
            data,
            args,
            results,
            regions: Range::EMPTY,
            loc,
        })
    }
    /// Appends an instruction with one result and gives the result.
    pub fn val(&mut self, op: Op, data: u32, args: &[Val], ty: P::Ty) -> Val {
        let i = self.emit(op, data, args, &[ty]);
        Val::value(self.body.insts[i].results.at(0))
    }
    pub fn results(&self, inst: InstId) -> Range<ValueId> {
        self.body.insts[inst].results
    }
    pub fn result(&self, inst: InstId, i: usize) -> Val {
        Val::value(self.body.insts[inst].results.at(i))
    }
    /// Appends an instruction with regions. Fill each of them with [`Builder::open`] and [`Builder::close`].
    pub fn begin(
        &mut self,
        op: Op,
        data: u32,
        args: &[Val],
        regions: usize,
        results: &[P::Ty],
    ) -> InstId {
        debug_assert!(op.has_regions());
        let args = self.body.args.extend(args.iter().copied());
        let results = self.body.values.extend(results.iter().copied());
        let regions = self
            .body
            .regions
            .extend((0..regions).map(|_| Region::default()));
        let (flags, loc) = (self.flags, self.loc);
        self.push(Inst {
            op,
            flags,
            data,
            args,
            results,
            regions,
            loc,
        })
    }
    /// Appends a `switch`. Each case is its list of values and whether it is the default.
    pub fn begin_switch(
        &mut self,
        value: Val,
        cases: &[(&[Val], bool)],
        results: &[P::Ty],
    ) -> InstId {
        let first = self.body.cases.next_id().0;
        for (values, default) in cases {
            let values = self.body.args.extend(values.iter().copied());
            self.body.cases.push(Case {
                values,
                default: *default,
            });
        }
        self.begin(Op::Switch, first, &[value], cases.len(), results)
    }
    fn open_region(&mut self, region: RegionId, params: &[P::Ty]) -> Range<ValueId> {
        let params = self.body.values.extend(params.iter().copied());
        self.body.regions[region].params = params;
        self.open.push(Open {
            region,
            insts: List::new(),
            ended: false,
        });
        params
    }
    /// Starts filling region `index` of `inst` and gives its parameters.
    pub fn open(&mut self, inst: InstId, index: usize, params: &[P::Ty]) -> Range<ValueId> {
        let region = self.body.insts[inst].regions.at(index);
        self.open_region(region, params)
    }
    /// Ends the current region. If it has no last instruction, `unreachable` is added.
    pub fn close(&mut self) {
        if !self.ended() {
            self.emit(Op::Unreachable, 0, &[], &[]);
        }
        if let Some(o) = self.open.pop() {
            let insts = self.body.order.extend(o.insts);
            self.body.regions[o.region].insts = insts;
        }
    }
    /// The last instruction of the current region so far.
    pub fn last(&self) -> Option<InstId> {
        self.open.last()?.insts.last().copied()
    }
    /// Whether some `if` or `switch` decides whether the current place runs.
    pub fn is_in_branch(&self) -> bool {
        let Some((_, around)) = self.open.split_last() else {
            return false;
        };
        // The construct that contains a region is the last instruction of the region around it so far.
        let mut constructs = around.iter().filter_map(|o| o.insts.last());
        constructs.any(|&i| matches!(self.body.insts[i].op, Op::If | Op::Switch))
    }
    /// How many `break`s leave an instruction so far. Those that can never run do not count.
    pub fn exits(&self, inst: InstId) -> u32 {
        self.exits.get(&inst).copied().unwrap_or(0)
    }
    /// Ends the current region and puts its content in the place of its construct, without the `break` at the end that leaves it.
    ///
    /// The construct must have no other region, and nothing else may leave it.
    pub fn dissolve(&mut self) {
        if !self.ended() {
            self.emit(Op::Unreachable, 0, &[], &[]);
        }
        let Some(mut inner) = self.open.pop() else {
            return;
        };
        let Some(around) = self.open.last_mut() else {
            return;
        };
        let construct = around.insts.pop();
        let jump = inner.insts.last().map(|i| self.body.insts[*i]);
        around.ended =
            !jump.is_some_and(|j| j.op == Op::Break && Some(InstId(j.data)) == construct);
        if !around.ended {
            inner.insts.pop();
        }
        around.insts.append(&mut inner.insts);
    }
    /// Gives the results of an instruction after its regions are known.
    pub fn set_results(&mut self, inst: InstId, results: &[P::Ty]) {
        let results = self.body.values.extend(results.iter().copied());
        self.body.insts[inst].results = results;
        self.made(inst);
    }
    pub fn set_data(&mut self, inst: InstId, data: u32) {
        self.body.insts[inst].data = data;
    }
    pub fn set_flags(&mut self, inst: InstId, flags: u16) {
        self.body.insts[inst].flags = flags;
    }
    pub fn add_flags(&mut self, inst: InstId, flags: u16) {
        self.body.insts[inst].flags |= flags;
    }
    pub fn jump(&mut self, op: Op, target: InstId, args: &[Val]) {
        self.emit(op, target.0, args, &[]);
    }
    /// Ends the current region when nothing leaves the instruction that was just finished.
    ///
    /// What would follow can never run.
    pub fn end_unless_left(&mut self, inst: InstId) {
        if self.exits(inst) == 0 {
            self.emit(Op::Unreachable, 0, &[], &[]);
        }
    }
    pub fn finish(mut self) -> Body<P> {
        while !self.open.is_empty() {
            self.close();
        }
        self.body
    }
}

/// What a pass changes while a body is copied. Everything it does not handle is copied as it is.
pub trait Edit<P: Phase, Q: Phase> {
    fn ty(&mut self, ty: P::Ty) -> Q::Ty;
    fn constant(&mut self, c: P::Const) -> Val;
    fn callee(&mut self, f: P::Callee) -> Q::Callee;
    /// Handles one instruction. Gives `false` to have it copied.
    ///
    /// A pass that handles an instruction with results has to say what replaces each of them, with [`Copier::map`].
    fn inst(&mut self, copy: &mut Copier<'_, P, Q>, id: InstId) -> bool;
    /// Runs after the copier has made parameters or results, at the first place where all of them can be used.
    ///
    /// Values that [`Edit::inst`] handled itself are not among them.
    fn made(&mut self, _copy: &mut Copier<'_, P, Q>, _old: Range<ValueId>) {}
}

/// Copies a body into another one, letting an [`Edit`] replace parts.
pub struct Copier<'a, P: Phase, Q: Phase> {
    pub src: &'a Body<P>,
    pub out: Builder<Q>,
    values: Table<ValueId, Option<Val>>,
    insts: Table<InstId, Option<InstId>>,
    /// Whether the values keep their names. Those of the library say nothing to somebody who reads the user's code.
    pub keeps_names: bool,
    /// The place that every instruction gets instead of its own.
    pub place: Option<Loc>,
    /// The new body ends when it has more instructions. Nobody can use it then, so whoever sets this has to look.
    pub most: usize,
}

impl<'a, P: Phase, Q: Phase> Copier<'a, P, Q> {
    /// Copies a whole body. The parameters keep their number and order.
    pub fn run(src: &'a Body<P>, edit: &mut impl Edit<P, Q>) -> Body<Q> {
        Copier::run_within(src, edit, usize::MAX)
    }
    /// The same for an edit that may make many instructions of one. When the result has more than `most`, it is of no use.
    pub fn run_within(src: &'a Body<P>, edit: &mut impl Edit<P, Q>, most: usize) -> Body<Q> {
        let params: List<Q::Ty> = src
            .params()
            .iter()
            .map(|v| edit.ty(src.values[v]))
            .collect();
        let mut c = Copier::new(src, Builder::new(&params));
        c.most = most;
        for (i, v) in src.params().iter().enumerate() {
            let new = c.out.param(i);
            c.map(v, new);
        }
        edit.made(&mut c, src.params());
        c.region_insts(src.root, edit);
        c.out.finish()
    }
    /// A copier that appends to a body under construction. The caller maps the parameters of `src`.
    pub fn new(src: &'a Body<P>, out: Builder<Q>) -> Self {
        let mut values = Table::new();
        values.resize(src.values.len(), None);
        let mut insts = Table::new();
        insts.resize(src.insts.len(), None);
        Copier {
            src,
            out,
            values,
            insts,
            keeps_names: true,
            place: None,
            most: usize::MAX,
        }
    }
    /// Says which new value stands for an old one.
    pub fn map(&mut self, old: ValueId, new: Val) {
        self.values[old] = Some(new);
        if self.keeps_names
            && let Some(&n) = self.src.names.get(&old)
            && let Some(v) = new.as_value()
            && !self.out.body.names.contains_key(&v)
        {
            self.out.body.names.insert(v, n);
        }
    }
    /// Says which new instruction the jumps to an old one go to.
    pub fn map_target(&mut self, old: InstId, new: InstId) {
        self.insts[old] = Some(new);
    }
    pub fn target(&self, old: InstId) -> InstId {
        self.insts[old].expect("the target of a jump encloses the jump")
    }
    /// The new operand for an old one.
    pub fn val(&self, v: Val, edit: &mut impl Edit<P, Q>) -> Val {
        match v.operand::<P::Const>() {
            Operand::Value(v) => self.values[v].expect("a value is defined before it is used"),
            Operand::Const(c) => edit.constant(c),
        }
    }
    pub fn vals(&self, vs: &[Val], edit: &mut impl Edit<P, Q>) -> List<Val> {
        vs.iter().map(|&v| self.val(v, edit)).collect()
    }
    /// Appends the instructions of an old region to the current new one.
    ///
    /// Stops when an edit has ended the new region, because the rest can never run and may use values that were never made.
    pub fn region_insts(&mut self, region: RegionId, edit: &mut impl Edit<P, Q>) {
        for i in self.src.regions[region].insts.iter() {
            if self.out.ended() {
                break;
            }
            if self.out.body.insts.len() > self.most {
                self.out.emit(Op::Unreachable, 0, &[], &[]);
                break;
            }
            let id = self.src.order[i];
            self.out.loc = self.place.unwrap_or(self.src.insts[id].loc);
            // What an edit writes in the place of precise arithmetic is precise as well.
            self.out.precise = self.src.insts[id].is_precise();
            if !edit.inst(self, id) {
                self.copy(id, edit);
            }
        }
        self.out.precise = false;
    }
    /// Copies region `index` of `old` into the same region of `new`.
    pub fn region(&mut self, old: InstId, new: InstId, index: usize, edit: &mut impl Edit<P, Q>) {
        self.region_to(old, index, new, index, edit);
    }
    /// Copies region `from` of `old` into region `index` of `new`.
    pub fn region_to(
        &mut self,
        old: InstId,
        from: usize,
        new: InstId,
        index: usize,
        edit: &mut impl Edit<P, Q>,
    ) {
        let region = self.src.insts[old].regions.at(from);
        let params = self.src.regions[region].params;
        let tys: List<Q::Ty> = params.iter().map(|v| edit.ty(self.src.values[v])).collect();
        let new_params = self.out.open(new, index, &tys);
        for (o, n) in params.iter().zip(new_params.iter()) {
            self.map(o, Val::value(n));
        }
        edit.made(self, params);
        self.region_insts(region, edit);
        self.out.close();
    }
    /// Copies one instruction with everything in it.
    pub fn copy(&mut self, id: InstId, edit: &mut impl Edit<P, Q>) {
        let src = self.src;
        let i = src.insts[id];
        let args = self.vals(src.args(id), edit);
        let results: List<Q::Ty> = i.results.iter().map(|v| edit.ty(src.values[v])).collect();
        self.out.loc = self.place.unwrap_or(i.loc);
        let new = match i.op {
            Op::Switch => {
                let cases: List<(List<Val>, bool)> = src
                    .cases_of(id)
                    .iter()
                    .map(|c| (self.vals(src.args.slice(c.values), edit), c.default))
                    .collect();
                let refs: List<(&[Val], bool)> = cases.iter().map(|(v, d)| (&v[..], *d)).collect();
                self.out.begin_switch(args[0], &refs, &results)
            }
            op if op.has_regions() => self.out.begin(op, i.data, &args, i.regions.len(), &results),
            op => {
                let data = match op {
                    Op::Break | Op::Continue | Op::Next => self.target(InstId(i.data)).0,
                    op if op.names_function() => {
                        edit.callee(P::Callee::new(i.data as usize)).index() as u32
                    }
                    _ => i.data,
                };
                self.out.emit(op, data, &args, &results)
            }
        };
        self.out.set_flags(new, i.flags);
        self.map_target(id, new);
        for r in 0..i.regions.len() {
            self.region(id, new, r, edit);
        }
        // The edit may have dropped every way out.
        if i.op.has_regions() {
            self.out.end_unless_left(new);
        }
        for (o, n) in i.results.iter().zip(self.out.results(new).iter()) {
            self.map(o, Val::value(n));
        }
        if !i.results.is_empty() {
            edit.made(self, i.results);
        }
    }
}
