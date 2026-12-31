//! Checks that a module keeps the rules of the IR.
//!
//! Passes and emitters rely on these rules without looking again, so a module that breaks one would end in a panic or in wrong code.
//! Only a text that somebody has changed breaks one through no fault of slag.
//! Each rule has to be true of what the passes make as well: what is true only until they start is checked where a text is read.
//! Debug builds and tests check after every pass.
//! Release builds check twice, so that such an error never becomes wrong output: when all types are known, and when all passes are done.

mod matrix;
mod tables;

use crate::body::*;
use crate::coop::{mul, outer};
use crate::module::*;
use crate::nodes::NodeKind;
use crate::op::*;
use crate::rays::{HitStep, RayStep, RayValue, trace_operands};
use crate::types::*;
use slag_base::{Code, Diag, Diags, Id, List, Names, Set, Severity, Span, Table, Text, text};

/// A rule that a module breaks.
struct Problem {
    what: Text,
    /// The place in the source from which the broken part comes, unless that is the library.
    span: Span,
    func: Option<FuncId>,
    unfit: Option<Unfit>,
}

/// Why an operation of the program has no meaning.
#[derive(Clone, Copy)]
enum Unfit {
    /// An operand is a vector without components.
    Empty,
    /// The operands have other types than those that the operation is made for.
    Types,
}

/// Says what is wrong with a module, or nothing.
pub fn verify<P: Expanded>(m: &Module<P>, names: &Names) -> List<Text> {
    problems(m, names).into_iter().map(|p| p.what).collect()
}

/// Reports the first thing that is wrong with a module as a mistake of slag.
pub fn check<P: Expanded>(m: &Module<P>, names: &Names, after: &str, diags: &mut Diags) {
    if let Some(p) = problems(m, names).first() {
        diags.push(p.mistake(after));
    }
}

/// Reports operations of the program that have no meaning for the types of their operands.
///
/// The library accepts more types for some functions than there are instructions for, as upstream does.
/// This is known when no type is open any more, and everything after it relies on it.
pub fn check_operands<P: Expanded>(m: &Module<P>, names: &Names, diags: &mut Diags) {
    for p in problems(m, names).iter() {
        let (what, help) = match p.unfit {
            None => {
                diags.push(p.mistake("the expansion"));
                continue;
            }
            Some(Unfit::Empty) => (
                "an operation on a vector without components",
                "give the vector at least one component",
            ),
            Some(Unfit::Types) => (
                "this operation for the types of its arguments",
                "convert the arguments to types that the operation is made for",
            ),
        };
        diags.push(Diag::unsupported(place_of(m, p), what, help));
    }
}

impl Problem {
    fn mistake(&self, after: &str) -> Diag {
        let what = text!("slag made a mistake in {after}: {}", self.what);
        Diag::new(Severity::Error, Code::INTERNAL, self.span, what)
    }
}

/// The place of a problem in the source of the program. What is wrong in a function of the library is wrong at its call.
fn place_of<P: Expanded>(m: &Module<P>, p: &Problem) -> Span {
    let mut span = p.span;
    let mut open: List<FuncId> = p.func.into_iter().collect();
    let mut seen = Set::from_iter(open.iter().copied());
    while span.is_none()
        && let Some(wanted) = open.pop()
    {
        for (id, f) in m.funcs.iter() {
            let b = &f.body;
            let mut calls = b.order.as_slice().iter().map(|&i| b.insts[i]);
            let found = calls.find(|i| i.op == Op::Call && i.data == wanted.0);
            if let Some(call) = found {
                span = Span::at(call.loc, 1);
                if !span.is_none() {
                    break;
                }
                if seen.insert(id) {
                    open.push(id);
                }
            }
        }
    }
    span
}

fn problems<P: Expanded>(m: &Module<P>, names: &Names) -> List<Problem> {
    let mut v = Verifier {
        // Types that the checks need may be missing from the tables, so work on a copy of these.
        m: Module {
            types: m.types.clone(),
            consts: m.consts.clone(),
            structs: m.structs.clone(),
            globals: m.globals.clone(),
            ..Module::default()
        },
        funcs: &m.funcs,
        names,
        problems: List::new(),
        place: Text::new(),
        span: Span::NONE,
        func: None,
        visible: Table::new(),
        parents: Table::new(),
    };
    for id in m.globals.ids() {
        let g = &m.globals[id];
        v.place = text!("global {}", names.get(g.name));
        v.span = g.span;
        if let Some(c) = g.init {
            let t = v.m.const_type(c);
            v.check(t == g.ty, || text!("the initial value has another type"));
        }
    }
    v.place = text!("a type");
    v.span = Span::NONE;
    for (_, t) in m.types.iter() {
        v.tensor_type(t);
        v.type_parts(t);
    }
    for (_, d) in m.structs.iter() {
        v.place = text!("struct {}", names.get(d.name));
        v.span = d.span;
        v.struct_def(d);
    }
    v.span = Span::NONE;
    for &c in used_constants(m).iter() {
        match m.consts.get(c) {
            Const::Calc { op, ty, args } => {
                v.place = text!("a calculation with constants");
                let ok = v.calc(*op, *ty, args);
                v.check(ok, || text!("wrong operands: {}", op.name()));
            }
            Const::Composite(ty, parts) => {
                v.place = text!("a constant");
                let ok = v.composite(*ty, parts);
                v.check(ok, || text!("it has other parts than its type"));
            }
            _ => {}
        }
    }
    v.place = text!("an array with a calculated length");
    for (_, t) in m.types.iter() {
        if let Type::LateArray { len, .. } = t {
            let len = v.m.const_type(len);
            let ok = matches!(v.m.ty(len), Type::Scalar(s) if s.is_int());
            v.check(ok, || text!("the length is no integer"));
        }
    }
    for id in m.funcs.ids() {
        v.place = text!("function {}", names.get(m.funcs[id].name));
        v.func = Some(id);
        v.func(&m.funcs[id]);
    }
    v.func = None;
    for (_, e) in m.entries.iter() {
        v.place = text!("entry point {}", names.get(e.name));
        v.span = m.funcs.get(e.func).map_or(Span::NONE, |f| f.span);
        v.check(e.func.index() < m.funcs.len(), || {
            text!("the function does not exist")
        });
        for t in e.threads {
            let ok = match t {
                Count::Known(_) => true,
                Count::Constant(g, _) => {
                    let g = &m.globals[g];
                    let ty = v.m.ty(g.ty).scalar();
                    matches!(g.kind, GlobalKind::Specialization(_))
                        && matches!(ty, Some(Scalar::I32 | Scalar::U32))
                }
            };
            v.check(ok, || {
                text!("a number of threads is not a specialization constant with 32 bits")
            });
        }
        v.check(e.setup.node.is_none() || e.stage == Stage::Node, || {
            text!("a node says how it starts, and nothing else does")
        });
        v.check(
            e.setup.patch.is_none_or(|f| f.index() < m.funcs.len()),
            || text!("the function for patches does not exist"),
        );
        v.exchanged(e);
    }
    v.problems
}

/// The constants that the program uses, and those that they are made of.
///
/// A constant that a pass has replaced stays in the table, so it may calculate with something that is no constant any more.
fn used_constants<P: Expanded>(m: &Module<P>) -> Set<ConstId> {
    let mut open: List<ConstId> = m.globals.iter().filter_map(|(_, g)| g.init).collect();
    open.extend(m.types.iter().filter_map(|(_, t)| match t {
        Type::LateArray { len, .. } => Some(len),
        _ => None,
    }));
    for (_, f) in m.funcs.iter() {
        for &i in f.body.order.as_slice() {
            open.extend(f.body.args(i).iter().filter_map(|a| a.as_const()));
        }
    }
    let mut used = Set::new();
    while let Some(c) = open.pop() {
        if c.index() < m.consts.len()
            && used.insert(c)
            && let Const::Composite(_, parts) | Const::Calc { args: parts, .. } = m.consts.get(c)
        {
            open.extend_from_slice(parts);
        }
    }
    used
}

/// Verifies in debug builds and stops with the module's text when it is wrong.
pub fn assert_valid<P: Expanded>(m: &Module<P>, names: &Names, after: &str) {
    if cfg!(debug_assertions) {
        let problems = verify(m, names);
        assert!(
            problems.is_empty(),
            "invalid IR after {after}:\n{}\n{}",
            problems.iter().fold(Text::new(), |mut t, p| {
                t.push_str(p);
                t.push('\n');
                t
            }),
            crate::print(m, names)
        );
    }
}

/// A numeric type taken apart. A scalar has no rows and no columns.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Shape {
    scalar: Scalar,
    rows: u8,
    cols: u8,
    /// The size of a cooperative vector or matrix, which has neither rows nor columns here.
    coop: Option<Coop>,
}

/// What two cooperative values need to have in common for calculating with both.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Coop {
    Vector(u32),
    Matrix(u32, u32, Scope),
}

fn shape(t: Type) -> Option<Shape> {
    let (scalar, rows, cols, coop) = match t {
        Type::Scalar(s) => (s, 0, 0, None),
        Type::Vector(s, n) => (s, 0, n, None),
        Type::Matrix {
            scalar, rows, cols, ..
        } => (scalar, rows, cols, None),
        Type::CoopVec { scalar, len } => (scalar, 0, 0, Some(Coop::Vector(len))),
        Type::CoopMat {
            scalar,
            rows,
            cols,
            scope,
            ..
        } => (scalar, 0, 0, Some(Coop::Matrix(rows, cols, scope))),
        _ => return None,
    };
    Some(Shape {
        scalar,
        rows,
        cols,
        coop,
    })
}

impl Shape {
    /// The number of rows, of columns and of numbers that are computed at once.
    fn size(self) -> (u8, u8, Option<Coop>) {
        (self.rows, self.cols, self.coop)
    }
    /// Whether it is a scalar or a vector.
    fn is_line(self) -> bool {
        self.rows == 0 && self.coop.is_none()
    }
}

struct Verifier<'a, P: Expanded> {
    /// The module without its functions.
    m: Module<P>,
    funcs: &'a Table<FuncId, Func<P>>,
    names: &'a Names,
    problems: List<Problem>,
    place: Text,
    span: Span,
    func: Option<FuncId>,
    visible: Table<ValueId, bool>,
    /// The instruction and the region number that contain each region being visited.
    parents: Table<InstId, Option<usize>>,
}

impl<P: Expanded> Verifier<'_, P> {
    fn check(&mut self, ok: bool, what: impl FnOnce() -> Text) {
        if !ok {
            let what = what();
            self.problems.push(Problem {
                what: text!("{}: {what}", self.place),
                span: self.span,
                func: self.func,
                unfit: None,
            });
        }
    }
    /// Whether an instruction can take these constants, of which the host may set some.
    fn calc(&mut self, op: Op, ty: TypeId, args: &[ConstId]) -> bool {
        if let (Op::Load, [c]) = (op, args)
            && let Const::Global(g) = *self.m.consts.get(*c)
        {
            let g = &self.m.globals[g];
            return g.ty == ty && matches!(g.kind, GlobalKind::Specialization(_));
        }
        let types: List<TypeId> = args.iter().map(|&c| self.m.const_type(c)).collect();
        let mut all = types.iter().chain([&ty]);
        crate::fold::can_wait(op)
            && all.all(|&t| matches!(self.m.ty(t), Type::Scalar(_)))
            && self.numbers(op, &types, &[ty]) == Some(true)
    }
    /// Whether an instruction that calculates with numbers has the right types.
    fn numbers(&mut self, op: Op, args: &[TypeId], results: &[TypeId]) -> Option<bool> {
        let one = |n: usize| args.len() == n && results.len() == 1;
        let ty = |v: &Self, k: usize| args.get(k).map(|&t| v.m.ty(t));
        Some(match op {
            // An array of resources may forget how many there are.
            Op::Cast if let Type::RuntimeArray { elem, .. } = self.m.ty(*results.first()?) => {
                let same = |t: Type| matches!(t, Type::Array { elem: e, .. } if e == elem);
                one(1) && same(ty(self, 0)?)
            }
            Op::Cast if let Type::Sampler { .. } = self.m.ty(*results.first()?) => {
                one(1) && matches!(ty(self, 0)?, Type::Sampler { .. })
            }
            Op::Cast => {
                let (a, r) = (shape(ty(self, 0)?)?, shape(self.m.ty(*results.first()?))?);
                one(1) && a.size() == r.size()
            }
            Op::Neg | Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Rem => {
                let n = if op == Op::Neg { 1 } else { 2 };
                self.same(args, results, n) && shape(ty(self, 0)?)?.scalar != Scalar::Bool
            }
            Op::BitNot | Op::BitAnd | Op::BitOr | Op::BitXor | Op::Shl | Op::Shr => {
                let n = if op == Op::BitNot { 1 } else { 2 };
                self.same(args, results, n) && shape(ty(self, 0)?)?.scalar.is_int()
            }
            Op::Not | Op::And | Op::Or => {
                let n = if op == Op::Not { 1 } else { 2 };
                self.same(args, results, n) && shape(ty(self, 0)?)?.scalar == Scalar::Bool
            }
            Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge => {
                let a = shape(ty(self, 0)?)?;
                let ordered = !matches!(op, Op::Eq | Op::Ne);
                one(2)
                    && args[0] == args[1]
                    && (!ordered || a.scalar != Scalar::Bool)
                    && results[0] == self.m.types.with_scalar(args[0], Scalar::Bool)
            }
            Op::Select => {
                let c = shape(ty(self, 0)?)?;
                let fits = match shape(self.m.ty(*results.first()?)) {
                    _ if c.cols == 0 && c.coop.is_none() => true,
                    Some(r) => r.size() == c.size(),
                    None => false,
                };
                one(3)
                    && c.scalar == Scalar::Bool
                    && args[1] == args[2]
                    && results[0] == args[1]
                    && fits
            }
            _ => false,
        })
    }
    fn func(&mut self, f: &Func<P>) {
        let b = &f.body;
        self.span = f.span;
        self.visible = Table::new();
        self.visible.resize(b.values.len(), false);
        self.parents = Table::new();
        self.parents.resize(b.insts.len(), None);
        self.check(f.params.len() == b.params().len(), || {
            text!("the number of parameters differs from the body")
        });
        for (p, v) in f.params.iter().zip(b.params().iter()) {
            let is_ptr = matches!(self.m.ty(b.values[v]), Type::Ptr { .. });
            self.check(p.mode == Mode::In || is_ptr, || {
                text!("a parameter that is written to is not a pointer")
            });
            let has_points = matches!(self.m.ty(b.values[v]), Type::Array { len: 1.., .. });
            self.check(p.patch.is_none() || has_points, || {
                text!("a parameter for a patch is not an array of points")
            });
            let is_node = matches!(self.m.ty(b.values[v]), Type::Node { .. });
            self.check(p.port.is_none() || is_node, || {
                text!("a parameter with records is of no such type")
            });
            if p.holds.is_some() {
                let is_used = b.args.as_slice().contains(&Val::value(v));
                self.check(!is_used, || {
                    text!("the code uses a parameter that a global stands for")
                });
            }
        }
        self.region(f, b.root, None);
    }
    fn region(&mut self, f: &Func<P>, r: RegionId, parent: Option<(InstId, usize)>) {
        let b = &f.body;
        let region = b.regions[r];
        for v in region.params.iter() {
            self.visible[v] = true;
        }
        let insts = b.insts_of(r);
        self.check(!insts.is_empty(), || text!("a region has no instructions"));
        for (k, &i) in insts.iter().enumerate() {
            let inst = &b.insts[i];
            self.span = Span::at(inst.loc, 1);
            let last = k + 1 == insts.len();
            self.check(last == inst.op.is_terminator(), || {
                text!(
                    "%{} {} {}",
                    i.0,
                    inst.op.name(),
                    if last {
                        "does not end its region"
                    } else {
                        "is not the last instruction of its region"
                    }
                )
            });
            for a in b.args(i) {
                if let Some(v) = a.as_value() {
                    let ok = v.index() < b.values.len() && self.visible[v];
                    self.check(ok, || {
                        text!("{} uses {v:?}, which is not visible there", inst.op.name())
                    });
                } else {
                    let ok = a
                        .as_const::<ConstId>()
                        .is_some_and(|c| c.index() < self.m.consts.len());
                    self.check(ok, || text!("{} uses a missing constant", inst.op.name()));
                }
            }
            self.inst(f, i, parent);
            for (n, r) in inst.regions.iter().enumerate() {
                self.parents[i] = Some(n);
                if inst.op == Op::Loop && n == 1 {
                    for v in b.regions[inst.regions.at(0)].params.iter() {
                        self.visible[v] = true;
                    }
                }
                self.region(f, r, Some((i, n)));
            }
            if inst.op == Op::Loop {
                for v in b.regions[inst.regions.at(0)].params.iter() {
                    self.visible[v] = false;
                }
            }
            self.parents[i] = None;
            for v in inst.results.iter() {
                self.visible[v] = true;
            }
        }
        // Values of a region end with it.
        for v in region.params.iter() {
            self.visible[v] = false;
        }
        for &i in insts {
            for v in b.insts[i].results.iter() {
                self.visible[v] = false;
            }
        }
    }
    fn types(&mut self, b: &Body<P>, vs: &[Val]) -> List<TypeId> {
        vs.iter().map(|&v| self.m.val_type(b, v)).collect()
    }
    fn value_types(&self, b: &Body<P>, vs: slag_base::Range<ValueId>) -> List<TypeId> {
        vs.iter().map(|v| b.values[v]).collect()
    }
    fn inst(&mut self, f: &Func<P>, id: InstId, parent: Option<(InstId, usize)>) {
        let b = &f.body;
        let i = &b.insts[id];
        let args = self.types(b, b.args(id));
        let results = self.value_types(b, i.results);
        let ok = self.rule(f, i, &args, &results, parent);
        if ok != Some(true) {
            let print = |v: &Self, ts: &[TypeId]| {
                let mut s = Text::new();
                for (k, t) in ts.iter().enumerate() {
                    if k > 0 {
                        s.push_str(", ");
                    }
                    s.push_str(&crate::print::Printer::new(&v.m, v.names).type_text(*t));
                }
                s
            };
            let (a, r) = (print(self, &args), print(self, &results));
            self.check(false, || {
                text!(
                    "wrong operands: {} ({a}) -> ({r}), data {}",
                    i.op.name(),
                    i.data
                )
            });
            // Only these come from functions that the program calls. Everything else is made by slag itself.
            let computes = i.op.effect() != Effect::Control && !i.op.names_function();
            if computes {
                let is_empty = |t: &TypeId| matches!(self.m.ty(*t), Type::Array { len: 0, .. });
                let unfit = match args.iter().any(is_empty) {
                    true => Unfit::Empty,
                    false => Unfit::Types,
                };
                if let Some(p) = self.problems.last_mut() {
                    p.unfit = Some(unfit);
                }
            }
        }
    }
    fn target(&self, b: &Body<P>, data: u32) -> Option<(InstId, usize)> {
        let t = InstId(data);
        if t.index() >= b.insts.len() {
            return None;
        }
        self.parents[t].map(|n| (t, n))
    }
    /// Whether the types of an instruction are right. `None` means that an operand is missing or of the wrong kind.
    fn rule(
        &mut self,
        f: &Func<P>,
        i: &Inst,
        args: &[TypeId],
        results: &[TypeId],
        parent: Option<(InstId, usize)>,
    ) -> Option<bool> {
        let b = &f.body;
        let ty = |v: &Self, k: usize| args.get(k).map(|&t| v.m.ty(t));
        let one = |n: usize| args.len() == n && results.len() == 1;
        let bool_ = self.m.types.scalar(Scalar::Bool);
        let uint = self.m.types.scalar(Scalar::U32);
        Some(match i.op {
            Op::Block => args.is_empty() && i.regions.len() == 1,
            Op::Loop => {
                let params = b.regions[i.regions.first()?].params;
                i.regions.len() == 2 && self.value_types(b, params)[..] == *args
            }
            Op::If => i.regions.len() == 2 && args == [bool_],
            Op::Switch => {
                let cases = (0..i.regions.len() as u32).map(|k| b.cases[CaseId(i.data + k)]);
                let defaults = cases.clone().filter(|c| c.default).count();
                let values = cases.flat_map(|c| b.args.slice(c.values));
                let mut values = values.map(|v| v.as_const::<ConstId>());
                args.len() == 1
                    && defaults == 1
                    && matches!(ty(self, 0)?, Type::Scalar(s) if s.is_int())
                    && values.all(|c| c.is_some_and(|c| self.m.const_type(c) == args[0]))
            }
            Op::Break => {
                let (t, _) = self.target(b, i.data)?;
                self.value_types(b, b.insts[t].results)[..] == *args
            }
            Op::Continue | Op::Next => {
                let (t, region) = self.target(b, i.data)?;
                let (from, to) = if i.op == Op::Continue { (0, 1) } else { (1, 0) };
                let params = b.regions[b.insts[t].regions.at(to)].params;
                b.insts[t].op == Op::Loop
                    && region == from
                    && self.value_types(b, params)[..] == *args
            }
            Op::Fallthrough => {
                let (t, region) = parent?;
                b.insts[t].op == Op::Switch && region + 1 < b.insts[t].regions.len()
            }
            Op::Return => match self.m.ty(f.result) {
                Type::Void => args.is_empty(),
                _ => args == [f.result],
            },
            Op::Unreachable | Op::Discard | Op::Barrier => args.is_empty() && results.is_empty(),
            Op::Var => {
                args.is_empty()
                    && matches!(
                        self.m.ty(*results.first()?),
                        Type::Ptr {
                            space: Space::Local,
                            ..
                        }
                    )
            }
            Op::Alloc => args.is_empty() && self.is_pointer(*results.first()?),
            Op::Shown => args.is_empty() && results.len() == 1,
            Op::Tell => {
                let steps = b.args.slice(i.args).get(2..)?;
                results.is_empty()
                    && steps.iter().all(|s| s.is_const())
                    && args[2..].iter().all(|&t| t == uint)
            }
            Op::Load => match ty(self, 0)? {
                Type::Ptr { to, .. } => one(1) && results[0] == to,
                _ => false,
            },
            Op::Store => match ty(self, 0)? {
                Type::Ptr { to, space } => {
                    let writable = !matches!(
                        space,
                        Space::Uniform | Space::Push | Space::Input | Space::Handle
                    );
                    args.len() == 2 && results.is_empty() && args[1] == to && writable
                }
                _ => false,
            },
            Op::FieldPtr => match (ty(self, 0)?, self.m.ty(*results.first()?)) {
                (Type::Ptr { to, space }, Type::Ptr { to: r, space: s }) => {
                    one(1) && space == s && self.field(to, i.data)? == r
                }
                _ => false,
            },
            Op::ElemPtr => match (ty(self, 0)?, self.m.ty(*results.first()?)) {
                (Type::Ptr { to, space }, Type::Ptr { to: r, space: s }) => {
                    one(2) && space == s && self.m.elem_type(to)? == r && self.is_index(args[1])
                }
                _ => false,
            },
            Op::StoreSwizzle => match ty(self, 0)? {
                Type::Ptr { to, .. } => {
                    let (v, s) = (shape(self.m.ty(to))?, Swizzle(i.data));
                    let part = self.m.types.vector(v.scalar, s.len() as u32);
                    args.len() == 2
                        && results.is_empty()
                        && s.is_distinct()
                        && s.iter().all(|c| c < v.cols as u32)
                        && args[1] == part
                }
                _ => false,
            },
            Op::Make => {
                let r = *results.first()?;
                match self.m.ty(r) {
                    Type::Struct(s) => {
                        let fields: List<TypeId> =
                            self.m.structs[s].fields.iter().map(|f| f.ty).collect();
                        fields[..] == *args
                    }
                    Type::Array { elem, len, .. } => {
                        args.len() == len as usize && args.iter().all(|&a| a == elem)
                    }
                    Type::Vector(s, n) => {
                        let mut count = 0;
                        for k in 0..args.len() {
                            let a = shape(ty(self, k)?)?;
                            if a.scalar != s || a.rows != 0 {
                                return Some(false);
                            }
                            count += a.cols.max(1);
                        }
                        count == n
                    }
                    Type::Matrix { rows, .. } => {
                        let row = self.m.elem_type(r)?;
                        args.len() == rows as usize && args.iter().all(|&a| a == row)
                    }
                    Type::CoopVec { len, .. } => {
                        let elem = self.m.elem_type(r)?;
                        args.len() == len as usize && args.iter().all(|&a| a == elem)
                    }
                    _ => false,
                }
            }
            Op::Splat => {
                let r = *results.first()?;
                match self.m.ty(r) {
                    Type::Array { elem, .. } => args == [elem],
                    Type::Vector(s, _)
                    | Type::Matrix { scalar: s, .. }
                    | Type::CoopVec { scalar: s, .. }
                    | Type::CoopMat { scalar: s, .. } => args == [self.m.types.scalar(s)],
                    _ => false,
                }
            }
            Op::Field => one(1) && self.field(args[0], i.data)? == results[0],
            Op::Elem => {
                one(2) && self.m.elem_type(args[0])? == results[0] && self.is_index(args[1])
            }
            Op::WithField => {
                one(2) && self.field(args[0], i.data)? == args[1] && results[0] == args[0]
            }
            Op::WithElem => {
                one(3)
                    && self.m.elem_type(args[0])? == args[2]
                    && self.is_index(args[1])
                    && results[0] == args[0]
            }
            Op::Swizzle => {
                let (v, s) = (shape(ty(self, 0)?)?, Swizzle(i.data));
                let r = self.m.types.vector(v.scalar, s.len() as u32);
                one(1)
                    && v.is_line()
                    && s.iter().all(|c| c < v.cols.max(1) as u32)
                    && results[0] == r
            }
            Op::WithSwizzle => {
                let (v, s) = (shape(ty(self, 0)?)?, Swizzle(i.data));
                let part = self.m.types.vector(v.scalar, s.len() as u32);
                one(2)
                    && v.is_line()
                    && s.is_distinct()
                    && s.iter().all(|c| c < v.cols as u32)
                    && args[1] == part
                    && results[0] == args[0]
            }
            Op::BitCast => {
                let bits = |s: Shape| s.scalar.bits() * s.cols.max(1) as u32;
                let (a, r) = (shape(ty(self, 0)?)?, shape(self.m.ty(*results.first()?))?);
                one(1)
                    && a.is_line()
                    && r.is_line()
                    && a.scalar != Scalar::Bool
                    && r.scalar != Scalar::Bool
                    && bits(a) == bits(r)
            }
            Op::PtrToInt => {
                one(1)
                    && self.has_address(args[0])
                    && results[0] == self.m.types.scalar(Scalar::U64)
            }
            Op::IntToPtr => {
                one(1)
                    && self.has_address(results[0])
                    && args[0] == self.m.types.scalar(Scalar::U64)
            }
            // Only a CPU has an address for memory of every kind.
            Op::PtrCast => {
                one(1)
                    && matches!(self.m.ty(args[0]), Type::Ptr { .. })
                    && self.is_pointer(results[0])
            }
            // Expansion leaves none of these.
            Op::MakeDyn
            | Op::OpenDyn
            | Op::Expand
            | Op::Each
            | Op::Take
            | Op::IsDyn
            | Op::AsType
            | Op::CreateDyn
            | Op::Reinterpret
            | Op::TanhSlope => false,
            Op::PtrOffset => {
                one(2)
                    && self.is_pointer(args[0])
                    && args[0] == results[0]
                    && self.is_index(args[1])
            }
            Op::Cast
            | Op::Neg
            | Op::Add
            | Op::Sub
            | Op::Mul
            | Op::Div
            | Op::Rem
            | Op::BitNot
            | Op::BitAnd
            | Op::BitOr
            | Op::BitXor
            | Op::Shl
            | Op::Shr
            | Op::Not
            | Op::And
            | Op::Or
            | Op::Eq
            | Op::Ne
            | Op::Lt
            | Op::Le
            | Op::Gt
            | Op::Ge
            | Op::Select => self.numbers(i.op, args, results)?,
            Op::Any | Op::All => {
                one(1) && shape(ty(self, 0)?)?.scalar == Scalar::Bool && results[0] == bool_
            }
            Op::IsNan | Op::IsInf | Op::IsFinite => {
                one(1)
                    && shape(ty(self, 0)?)?.scalar.is_float()
                    && results[0] == self.m.types.with_scalar(args[0], Scalar::Bool)
            }
            Op::Abs | Op::Sign => {
                let s = shape(ty(self, 0)?)?.scalar;
                self.same(args, results, 1) && (s.is_float() || s.is_signed())
            }
            Op::Min | Op::Max | Op::Clamp | Op::Mad => {
                let n = if matches!(i.op, Op::Clamp | Op::Mad) {
                    3
                } else {
                    2
                };
                self.same(args, results, n) && shape(ty(self, 0)?)?.scalar != Scalar::Bool
            }
            Op::Ldexp => {
                let (x, e) = (shape(ty(self, 0)?)?, shape(ty(self, 1)?)?);
                one(2) && x.scalar.is_float() && x.size() == e.size() && results[0] == args[0]
            }
            Op::Floor
            | Op::Ceil
            | Op::Round
            | Op::Trunc
            | Op::Frac
            | Op::Sqrt
            | Op::RSqrt
            | Op::Rcp
            | Op::Exp
            | Op::Exp2
            | Op::Exp10
            | Op::Log
            | Op::Log2
            | Op::Log10
            | Op::Sin
            | Op::Cos
            | Op::Tan
            | Op::Asin
            | Op::Acos
            | Op::Atan
            | Op::Sinh
            | Op::Cosh
            | Op::Tanh
            | Op::Asinh
            | Op::Acosh
            | Op::Atanh
            | Op::Degrees
            | Op::Radians
            | Op::Saturate
            | Op::Ddx
            | Op::Ddy
            | Op::Fwidth => self.same(args, results, 1) && shape(ty(self, 0)?)?.scalar.is_float(),
            Op::Pow | Op::Atan2 | Op::Step => {
                self.same(args, results, 2) && shape(ty(self, 0)?)?.scalar.is_float()
            }
            Op::Fma | Op::Lerp | Op::SmoothStep => {
                self.same(args, results, 3) && shape(ty(self, 0)?)?.scalar.is_float()
            }
            Op::Modf => args.len() == 1 && results == [args[0], args[0]],
            Op::Frexp => {
                args.len() == 1
                    && results == [args[0], self.m.types.with_scalar(args[0], Scalar::I32)]
            }
            Op::Dot => {
                let a = shape(ty(self, 0)?)?;
                one(2)
                    && args[0] == args[1]
                    && a.is_line()
                    && results[0] == self.m.types.scalar(a.scalar)
            }
            Op::Cross => {
                let a = shape(ty(self, 0)?)?;
                self.same(args, results, 2) && a.is_line() && a.cols == 3
            }
            Op::Length => {
                let a = shape(ty(self, 0)?)?;
                one(1)
                    && a.scalar.is_float()
                    && a.is_line()
                    && results[0] == self.m.types.scalar(a.scalar)
            }
            Op::Distance => {
                let a = shape(ty(self, 0)?)?;
                one(2)
                    && a.scalar.is_float()
                    && args[0] == args[1]
                    && results[0] == self.m.types.scalar(a.scalar)
            }
            Op::Normalize => self.same(args, results, 1),
            Op::Reflect => self.same(args, results, 2),
            Op::FaceForward => self.same(args, results, 3),
            Op::Refract => {
                let a = shape(ty(self, 0)?)?;
                one(3)
                    && args[0] == args[1]
                    && args[2] == self.m.types.scalar(a.scalar)
                    && results[0] == args[0]
            }
            Op::MatMul => {
                let (a, c) = (shape(ty(self, 0)?)?, shape(ty(self, 1)?)?);
                let r = shape(self.m.ty(*results.first()?))?;
                let fits = match (a.rows, c.rows) {
                    (0, 0) => false,
                    (0, _) => a.cols == c.rows && (r.rows, r.cols) == (0, c.cols),
                    (_, 0) => a.cols == c.cols && (r.rows, r.cols) == (0, a.rows),
                    _ => a.cols == c.rows && (r.rows, r.cols) == (a.rows, c.cols),
                };
                // A result with one component is a scalar.
                let single = |rows: u8, cols: u8| rows == 0 && cols == 1;
                let one_component = match (a.rows, c.rows) {
                    (0, _) => single(0, c.cols),
                    (_, 0) => single(0, a.rows),
                    _ => false,
                } && r.cols == 0;
                one(2) && a.scalar == c.scalar && a.scalar == r.scalar && (fits || one_component)
            }
            Op::Transpose => {
                let (a, r) = (shape(ty(self, 0)?)?, shape(self.m.ty(*results.first()?))?);
                one(1) && a.scalar == r.scalar && (a.rows, a.cols) == (r.cols, r.rows)
            }
            Op::Determinant => {
                let a = shape(ty(self, 0)?)?;
                one(1) && a.rows == a.cols && results[0] == self.m.types.scalar(a.scalar)
            }
            Op::Inverse => {
                let a = shape(ty(self, 0)?)?;
                self.same(args, results, 1) && a.rows == a.cols && a.rows > 0
            }
            Op::CountBits | Op::FirstBitHigh | Op::FirstBitLow => {
                let (a, r) = (shape(ty(self, 0)?)?, shape(self.m.ty(*results.first()?))?);
                one(1) && a.scalar.is_int() && r.scalar.is_int() && a.cols == r.cols
            }
            Op::ReverseBits => self.same(args, results, 1) && shape(ty(self, 0)?)?.scalar.is_int(),
            Op::BitFieldExtract => {
                one(3)
                    && args[0] == results[0]
                    && args[1..] == [uint, uint]
                    && shape(ty(self, 0)?)?.scalar.is_int()
            }
            Op::BitFieldInsert => {
                one(4)
                    && args[..2] == [results[0], results[0]]
                    && args[2..] == [uint, uint]
                    && shape(ty(self, 0)?)?.scalar.is_int()
            }
            Op::F32ToF16 => {
                let a = shape(ty(self, 0)?)?;
                one(1)
                    && a.scalar == Scalar::F32
                    && results[0] == self.m.types.with_scalar(args[0], Scalar::U32)
            }
            Op::F16ToF32 => {
                let a = shape(ty(self, 0)?)?;
                one(1)
                    && a.scalar == Scalar::U32
                    && results[0] == self.m.types.with_scalar(args[0], Scalar::F32)
            }
            Op::MulWide => args.len() == 2 && args[0] == args[1] && results == [args[0], args[0]],
            Op::Pack | Op::Unpack => one(1),
            Op::TexSample | Op::TexGather => self.sample(i, args, results)?,
            Op::TexLoad => {
                let Type::Texture(t) = ty(self, 0)? else {
                    return Some(false);
                };
                let s = Sample::from_bits(i.data);
                let level =
                    t.multisample || (t.access == Access::Read && t.shape != TexShape::Buffer);
                let n = 2 + level as usize + s.offset as usize;
                args.len() == n
                    && results.len() == 1 + s.status as usize
                    && self.is_texel(&t, results[0])
                    && shape(ty(self, 1)?)?.scalar.is_int()
                    && t.is_place(shape(ty(self, 1)?)?.cols.max(1) as u32)
            }
            Op::TexStore => {
                let Type::Texture(t) = ty(self, 0)? else {
                    return Some(false);
                };
                let n = t.place_operands();
                args.len() == n + 1
                    && results.is_empty()
                    && t.access.writes()
                    && self.is_texel(&t, args[n])
                    && args[2..n].iter().all(|&s| self.is_index(s))
                    && t.is_place(shape(ty(self, 1)?)?.cols.max(1) as u32)
            }
            Op::TexSize => {
                let Type::Texture(t) = ty(self, 0)? else {
                    return Some(false);
                };
                let r = self.m.types.vector(Scalar::U32, t.texel_coords());
                matches!(args.len(), 1 | 2) && results == [r]
            }
            Op::TexLevels | Op::TexSamples => {
                one(1) && matches!(ty(self, 0)?, Type::Texture(_)) && results[0] == uint
            }
            Op::TexSamplePosition => {
                one(2)
                    && matches!(ty(self, 0)?, Type::Texture(_))
                    && self.is_index(args[1])
                    && results[0] == self.m.types.vector(Scalar::F32, 2)
            }
            Op::Resident => one(1) && args[0] == uint && results[0] == bool_,
            Op::BufLoadStatus => {
                let fits = match ty(self, 0)? {
                    Type::StructuredBuffer { elem, .. } => results.first() == Some(&elem),
                    Type::ByteBuffer { .. } => true,
                    _ => false,
                };
                fits && args.len() == 2 && results.len() == 2 && results[1] == uint
            }
            Op::TexFeedback | Op::TexFootprint => {
                let s = Sample::from_bits(i.data);
                let footprint = i.op == Op::TexFootprint;
                let at = usize::from(!footprint);
                let (Type::Texture(first), Type::Texture(t)) = (ty(self, 0)?, ty(self, at)?) else {
                    return Some(false);
                };
                let level = match s.level {
                    Level::Bias | Level::Explicit => 1,
                    Level::Gradient => 2,
                    _ => 0,
                };
                let n = 3 + at + level + s.min_level as usize;
                if !footprint {
                    return Some(
                        args.len() == n && results.is_empty() && first.access.is_feedback(),
                    );
                }
                let place = self.m.types.vector(Scalar::U32, t.shape.coords());
                let mask = self.m.types.vector(Scalar::U32, 2);
                args.len() == n + 2
                    && args[n..] == [uint, bool_]
                    && results == [bool_, place, place, mask, uint, uint]
            }
            Op::SubpassLoad => {
                let Type::Texture(t) = ty(self, 0)? else {
                    return Some(false);
                };
                one(1 + t.multisample as usize)
                    && t.shape == TexShape::Subpass
                    && results[0] == t.elem
                    && matches!(self.m.ty(t.elem), Type::Scalar(_) | Type::Vector(..))
            }
            Op::TexLod => {
                let Type::Texture(t) = ty(self, 0)? else {
                    return Some(false);
                };
                one(3 - t.combined as usize)
            }
            Op::TexAtomic => {
                let Type::Texture(t) = ty(self, 0)? else {
                    return Some(false);
                };
                let what = Atomic::from_bits(i.data);
                // What names the texel stands for the one address of other atomic instructions.
                let first = t.place_operands();
                let n = what.operands() + first - 1;
                let orders = args.get(n..)?;
                (orders.is_empty() || orders.len() == what.orders())
                    && orders.iter().all(|&t| self.is_index(t))
                    && args[2..first].iter().all(|&s| self.is_index(s))
                    && args[first..n].iter().all(|&a| a == t.elem)
                    && results == [t.elem]
            }
            Op::TexCombine => match (ty(self, 0)?, ty(self, 1)?, self.m.ty(*results.first()?)) {
                (Type::Texture(t), Type::Sampler { .. }, Type::Texture(whole)) => {
                    let of_whole = Texture {
                        combined: false,
                        ..whole
                    };
                    one(2) && whole.combined && t == of_whole
                }
                _ => false,
            },
            Op::TexPart => match (ty(self, 0)?, self.m.ty(*results.first()?)) {
                (Type::Texture(whole), Type::Texture(t)) => {
                    one(1)
                        && whole.combined
                        && Texture {
                            combined: true,
                            ..t
                        } == whole
                }
                (Type::Texture(whole), Type::Sampler { .. }) => one(1) && whole.combined,
                _ => false,
            },
            Op::ResourceAt => {
                one(1)
                    && match self.m.ty(results[0]) {
                        Type::AccelerationStructure => {
                            matches!(ty(self, 0)?, Type::Vector(Scalar::U32, 2))
                        }
                        made => {
                            made.is_resource() && matches!(ty(self, 0)?, Type::Scalar(Scalar::U64))
                        }
                    }
            }
            Op::ResourceAs => {
                one(1)
                    && matches!(ty(self, 0)?, Type::Untyped { .. })
                    && self.m.ty(results[0]).is_resource()
            }
            Op::DescriptorHeap => match self.m.ty(*results.first()?) {
                Type::RuntimeArray { elem, .. } => {
                    one(1) && self.is_index(args[0]) && self.is_named(elem)
                }
                _ => false,
            },
            Op::Descriptor => {
                one(1)
                    && matches!(ty(self, 0)?, Type::Vector(Scalar::U32, 2))
                    && self.is_named(*results.first()?)
            }
            Op::ConstPtr => match (ty(self, 0)?, self.m.ty(*results.first()?)) {
                (
                    Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. },
                    Type::Ptr { to, space },
                ) => one(1) && elem == to && space == Space::Uniform,
                (
                    Type::StructuredBuffer {
                        elem, single: true, ..
                    },
                    Type::Ptr { to, space },
                ) => one(1) && elem == to && space == Space::Storage,
                _ => false,
            },
            Op::BufPtr => match (ty(self, 0)?, self.m.ty(*results.first()?)) {
                (
                    Type::StructuredBuffer {
                        elem,
                        single: false,
                        ..
                    },
                    Type::Ptr { to, space },
                ) => one(2) && elem == to && space == Space::Storage && self.is_index(args[1]),
                _ => false,
            },
            Op::BufStride => {
                one(1)
                    && results[0] == uint
                    && matches!(ty(self, 0)?, Type::StructuredBuffer { .. })
            }
            Op::BufLen | Op::BufCount => {
                let has_length = match ty(self, 0)? {
                    t @ Type::StructuredBuffer { single: true, .. } => {
                        matches!(i.op, Op::BufLen) && self.m.open_member(t).is_some()
                    }
                    Type::StructuredBuffer { .. } | Type::ByteBuffer { .. } => true,
                    _ => false,
                };
                one(1) && results[0] == uint && has_length
            }
            Op::BufAppend => match ty(self, 0)? {
                Type::StructuredBuffer { elem, access, .. } => {
                    args.len() == 2 && args[1] == elem && access == Access::Append
                }
                _ => false,
            },
            Op::BufConsume => match ty(self, 0)? {
                Type::StructuredBuffer { elem, access, .. } => {
                    one(1) && results[0] == elem && access == Access::Consume
                }
                _ => false,
            },
            Op::ByteLoad => {
                one(2) && matches!(ty(self, 0)?, Type::ByteBuffer { .. }) && self.is_index(args[1])
            }
            Op::ByteStore => match ty(self, 0)? {
                Type::ByteBuffer { access } => {
                    args.len() == 3
                        && results.is_empty()
                        && access.writes()
                        && self.is_index(args[1])
                }
                _ => false,
            },
            Op::CoopLoad => {
                one(2)
                    && self.is_place(args[0], false)
                    && self.is_index(args[1])
                    && self.is_coop_vec(results[0])
            }
            Op::CoopStore | Op::CoopSum => {
                args.len() == 3
                    && results.is_empty()
                    && self.is_place(args[0], true)
                    && self.is_index(args[1])
                    && self.is_coop_vec(args[2])
            }
            Op::CoopMul => {
                let place = |k: usize| self.is_place(args[k], false) && self.is_index(args[k + 1]);
                mul::COUNTS.contains(&args.len())
                    && results.len() == 1
                    && self.is_coop_vec(args[mul::INPUT])
                    && self.is_coop_vec(results[0])
                    && place(mul::MATRIX)
                    && args.get(mul::BIAS).is_none_or(|_| place(mul::BIAS))
                    && self.is_index(args[mul::STRIDE])
            }
            Op::CoopOuter => {
                args.len() == outer::COUNT
                    && results.is_empty()
                    && self.is_place(args[0], true)
                    && self.is_index(args[1])
                    && self.is_coop_vec(args[2])
                    && self.is_coop_vec(args[3])
                    && self.is_index(args[outer::STRIDE])
            }
            Op::CoopMatLoad
            | Op::CoopMatStore
            | Op::CoopMatMulAdd
            | Op::CoopMatLength
            | Op::CoopMatTranspose
            | Op::CoopMatReduce
            | Op::CoopMatMap
            | Op::CoopMatElem
            | Op::CoopMatPlace
            | Op::TensorNew
            | Op::TensorSet
            | Op::TensorLoad
            | Op::TensorDecode
            | Op::TensorStore
            | Op::TensorPlace => self.matrix(i, args, results)?,
            Op::BytePtr => {
                one(2)
                    && matches!(ty(self, 0)?, Type::ByteBuffer { .. })
                    && self.is_index(args[1])
                    && matches!(
                        self.m.ty(results[0]),
                        Type::Ptr {
                            space: Space::Storage,
                            ..
                        }
                    )
            }
            Op::Atomic => {
                let Type::Ptr { to, .. } = ty(self, 0)? else {
                    return Some(false);
                };
                let what = Atomic::from_bits(i.data);
                let n = what.operands();
                let orders = args.get(n..)?;
                (orders.is_empty() || orders.len() == what.orders())
                    && orders.iter().all(|&t| self.is_index(t))
                    && args[1..n].iter().all(|&a| a == to)
                    && results == [to]
            }
            Op::Wave => results.len() == 1 && self.is_wave(Wave::from_bits(i.data), args),
            Op::SystemValue => results.len() == 1,
            Op::Attribute => {
                let what = Attribute::from_bits(i.data);
                let place = match args.get(1) {
                    None => what == Attribute::Centroid,
                    Some(&t) if what == Attribute::Snapped => match ty(self, 0)? {
                        Type::Ptr { .. } => matches!(self.m.ty(t), Type::Vector(Scalar::F32, 2)),
                        _ => matches!(self.m.ty(t), Type::Vector(Scalar::I32 | Scalar::F32, 2)),
                    },
                    Some(&t) => what != Attribute::Centroid && self.is_index(t),
                };
                let value = match ty(self, 0)? {
                    Type::Ptr { to, .. } => to,
                    _ => args[0],
                };
                place && args.len() <= 2 && results == [value]
            }
            Op::TargetSamples => args.is_empty() && results == [uint],
            Op::IsHelper => args.is_empty() && results == [bool_],
            Op::SamplePosition => {
                one(1)
                    && self.is_index(args[0])
                    && matches!(self.m.ty(results[0]), Type::Vector(Scalar::F32, 2))
            }
            Op::Clock => {
                args.is_empty()
                    && results.len() == 1
                    && matches!(
                        self.m.ty(results[0]),
                        Type::Vector(Scalar::U32, 2) | Type::Scalar(Scalar::U64)
                    )
            }
            Op::EmitVertex => match args {
                [] => results.is_empty(),
                [o, v] => {
                    results.is_empty() && self.outlet(*o, true).is_some_and(|(of, _)| of == *v)
                }
                _ => false,
            },
            Op::EndStrip => {
                let stream = |o: &TypeId| self.outlet(*o, true).is_some();
                args.len() <= 1 && args.iter().all(stream) && results.is_empty()
            }
            Op::OutletPtr => {
                let (_, elem) = self.outlet(*args.first()?, false)?;
                let to = match self.m.ty(*results.first()?) {
                    Type::Ptr {
                        to,
                        space: Space::Output,
                    } => to,
                    _ => return Some(false),
                };
                one(2) && self.is_index(args[1]) && Some(to) == elem
            }
            Op::OutletSet => {
                let (_, elem) = self.outlet(*args.first()?, false)?;
                results.is_empty()
                    && args.len() == 3
                    && self.is_index(args[1])
                    && Some(args[2]) == elem
            }
            Op::MeshCounts => results.is_empty() && args == [uint, uint],
            Op::DispatchMesh => {
                results.is_empty()
                    && args.len() == 4
                    && args[..3] == [uint; 3]
                    && matches!(ty(self, 3)?, Type::Ptr { .. })
            }
            Op::TessFactors => {
                let float = |t: &TypeId| self.m.ty(*t).scalar() == Some(Scalar::F32);
                args.len() == 2 && results.len() >= 2 && args.iter().chain(results).all(float)
            }
            Op::RayQuery => {
                let (operands, result) = RayStep::from_bits(i.data).signature(&mut self.m.types);
                self.is_query(*args.first()?)
                    && args[1..] == operands[..]
                    && results.first() == result.as_ref()
                    && results.len() <= 1
            }
            Op::RayQueryGet => {
                let ty = RayValue::from_bits(i.data).ty(&mut self.m.types);
                one(1) && self.is_query(args[0]) && self.is_alike(results[0], ty)
            }
            Op::HitObject => {
                let step = HitStep::from_bits(i.data);
                let wanted = step.signature(&mut self.m.types);
                let (hit, args) = args.split_first()?;
                let (first, rest) = args.split_at_checked(wanted.len())?;
                let [float, uint] = [Scalar::F32, Scalar::U32].map(|s| self.m.types.scalar(s));
                let is_time = |t: &[TypeId]| t.is_empty() || *t == [float];
                self.is_hit(*hit)
                    && first == &wanted[..]
                    && results.is_empty()
                    && match (step, rest) {
                        (HitStep::Trace, [p, time @ ..]) => self.is_address(*p) && is_time(time),
                        // Where attributes are a variable of their own, this is its address.
                        (HitStep::Make | HitStep::MakeAt, [_, time @ ..])
                        | (HitStep::Miss, time) => is_time(time),
                        (HitStep::Empty | HitStep::SetRecord, []) => true,
                        (HitStep::FromQuery, [query]) => self.is_query(*query),
                        (HitStep::FromQuery, [query, kind, _]) => {
                            self.is_query(*query) && *kind == uint
                        }
                        (HitStep::Invoke | HitStep::Attributes, [p]) => self.is_address(*p),
                        _ => false,
                    }
            }
            Op::HitObjectGet => {
                let value = RayValue::from_bits(i.data);
                let ty = value.ty(&mut self.m.types);
                let operands = if value == RayValue::RootConstant {
                    2
                } else {
                    1
                };
                one(operands) && self.is_hit(args[0]) && self.is_alike(results[0], ty)
            }
            Op::ReorderThread => {
                let uint = self.m.types.scalar(Scalar::U32);
                let hint = match args {
                    [hit, hint @ ..] if self.is_hit(*hit) => hint,
                    _ => args,
                };
                let is_hint = *hint == [uint, uint] || hint.is_empty() && !args.is_empty();
                is_hint && results.is_empty()
            }
            Op::RayGet => {
                let ty = RayValue::from_bits(i.data).ty(&mut self.m.types);
                one(0) && self.is_alike(results[0], ty)
            }
            Op::NodeRecord => {
                let (of, kind) = self.node(*args.first()?)?;
                let to = match self.m.ty(*results.first()?) {
                    Type::Ptr {
                        to,
                        space: Space::Record,
                    } => to,
                    _ => return Some(false),
                };
                one(2) && kind.is_records() && self.is_index(args[1]) && to == of
            }
            Op::NodeCount => one(1) && self.node(args[0])?.1.is_input() && results[0] == uint,
            Op::NodeElem => {
                let (array, node) = (self.node(*args.first()?)?, self.node(*results.first()?)?);
                one(2)
                    && self.is_index(args[1])
                    && array.1.elem() == Some(node.1)
                    && array.0 == node.0
            }
            Op::NodeIsValid => {
                let is_bool = matches!(self.m.ty(*results.first()?), Type::Scalar(Scalar::Bool));
                one(1) && !self.node(args[0])?.1.is_records() && is_bool
            }
            Op::NodeAllocate => {
                let (node, records) = (self.node(*args.first()?)?, self.node(*results.first()?)?);
                one(2)
                    && args[1] == uint
                    && node.1 == NodeKind::Output
                    && matches!(records.1, NodeKind::ThreadOutputs | NodeKind::GroupOutputs)
                    && node.0 == records.0
            }
            Op::NodeIncrement => {
                let (_, kind) = self.node(*args.first()?)?;
                args[1..] == [uint] && results.is_empty() && kind == NodeKind::EmptyOutput
            }
            Op::NodeComplete => {
                let (_, kind) = self.node(*args.first()?)?;
                let given = kind.is_records() && !kind.is_input();
                args.len() == 1 && results.is_empty() && (given || kind == NodeKind::EmptyOutput)
            }
            Op::MemoryBarrier => {
                let known = b
                    .args
                    .slice(i.args)
                    .iter()
                    .all(|a| a.as_const::<ConstId>().is_some());
                known && args == [uint, uint] && results.is_empty()
            }
            Op::TraceRay => {
                let wanted = trace_operands(&mut self.m.types);
                let (first, rest) = args.split_at_checked(wanted.len())?;
                let float = |t: &TypeId| self.m.ty(*t) == Type::Scalar(Scalar::F32);
                first == &wanted[..]
                    && results.is_empty()
                    && matches!(rest, [p, time @ ..] if self.is_address(*p) && time.len() <= 1 && time.iter().all(float))
            }
            Op::CallShader => {
                let index = Type::Scalar(Scalar::U32);
                args.len() == 2
                    && results.is_empty()
                    && ty(self, 0)? == index
                    && self.is_address(args[1])
            }
            Op::Exchanged => {
                let int = self.m.types.scalar(Scalar::I32);
                *args == [int] && matches!(*results, [t] if self.is_address(t))
            }
            Op::ReportHit => {
                let [float, uint, bool_] =
                    [Scalar::F32, Scalar::U32, Scalar::Bool].map(|s| self.m.types.scalar(s));
                matches!(args, [t, kind] | [t, kind, _] if *t == float && *kind == uint)
                    && *results == [bool_]
            }
            Op::EndHit => args.is_empty() && results.is_empty(),
            Op::Interlock | Op::DebugBreak => args.is_empty() && results.is_empty(),
            Op::UniformLoad => {
                one(1) && matches!(ty(self, 0)?, Type::Ptr { to, .. } if to == results[0])
            }
            Op::Abort => {
                results.is_empty()
                    && args
                        .first()
                        .is_none_or(|&a| matches!(self.m.ty(a), Type::String))
            }
            Op::Call => {
                let g = self.funcs.get(FuncId(i.data))?;
                let params: List<TypeId> =
                    g.body.params().iter().map(|v| g.body.values[v]).collect();
                let result = g.result;
                let result_ok = match self.m.ty(result) {
                    Type::Void => results.is_empty(),
                    _ => results == [result],
                };
                params[..] == *args && result_ok
            }
            Op::Asm | Op::Native | Op::NativeRead => results.len() <= 1,
            Op::Header => {
                args.len() == 1 && results.is_empty() && matches!(ty(self, 0)?, Type::String)
            }
            Op::Printf => matches!(ty(self, 0)?, Type::String) && results.is_empty(),
            Op::NonUniform => self.same(args, results, 1),
            Op::StringHash => {
                one(1)
                    && matches!(ty(self, 0)?, Type::String)
                    && matches!(self.m.ty(results[0]), Type::Scalar(Scalar::I32))
            }
        })
    }
    /// Whether two types are the same for values, for which the order of a matrix in memory does not count.
    fn is_alike(&self, a: TypeId, b: TypeId) -> bool {
        let shapes = [a, b].map(|t| shape(self.m.ty(t)));
        a == b || shapes[0].is_some() && shapes[0] == shapes[1]
    }
    /// Whether it is more than the address of something that only this function sees, which no value can hold.
    fn is_value(&self, t: TypeId) -> bool {
        !self.is_address(t) || self.is_pointer(t)
    }
    fn is_address(&self, t: TypeId) -> bool {
        matches!(self.m.ty(t), Type::Ptr { .. })
    }
    /// Whether it is the address of a hit object.
    fn is_hit(&self, t: TypeId) -> bool {
        match self.m.ty(t) {
            Type::Ptr { to, .. } => self.m.ty(to) == Type::HitObject,
            _ => false,
        }
    }
    /// Whether it is the address of a query.
    fn is_query(&self, t: TypeId) -> bool {
        match self.m.ty(t) {
            Type::Ptr { to, .. } => matches!(self.m.ty(to), Type::RayQuery { .. }),
            _ => false,
        }
    }
    /// What an outlet holds, and the type of each part if it is not a stream.
    fn outlet(&self, t: TypeId, stream: bool) -> Option<(TypeId, Option<TypeId>)> {
        match self.m.ty(t) {
            Type::Outlet { of, kind } if kind.is_stream() == stream => {
                let elem = match self.m.ty(of) {
                    Type::Array { elem, .. } => Some(elem),
                    _ => None,
                };
                Some((of, elem))
            }
            _ => None,
        }
    }
    /// What a value of a work graph holds, and what it is.
    fn node(&self, t: TypeId) -> Option<(TypeId, NodeKind)> {
        match self.m.ty(t) {
            Type::Node { of, kind } => Some((of, kind)),
            _ => None,
        }
    }
    fn same(&self, args: &[TypeId], results: &[TypeId], n: usize) -> bool {
        args.len() == n && results.len() == 1 && args.iter().all(|&a| a == results[0])
    }
    fn is_wave(&self, w: Wave, args: &[TypeId]) -> bool {
        // Threads have nothing to say about a value without parts.
        let is_empty = |t: &TypeId| matches!(self.m.ty(*t), Type::Array { len: 0, .. });
        if args.first().is_some_and(is_empty) {
            return false;
        }
        let is_mask = |t: &TypeId| {
            matches!(
                self.m.ty(*t),
                Type::Vector(Scalar::U32, 4) | Type::Scalar(Scalar::U32)
            )
        };
        match w {
            Wave::IsFirstLane | Wave::LaneCount | Wave::LaneIndex => args.is_empty(),
            Wave::ReadLane | Wave::Shuffle | Wave::QuadReadLane => {
                args.len() == 2 && self.is_index(args[1])
            }
            Wave::Rotate => {
                matches!(args.len(), 2 | 3) && args[1..].iter().all(|&t| self.is_index(t))
            }
            _ if w.takes_sets() => matches!(args.len(), 1 | 2) && args[1..].iter().all(is_mask),
            _ => args.len() == 1,
        }
    }
    /// Where a target has no cooperative vectors but operations on them, arrays hold their numbers.
    fn is_coop_vec(&self, t: TypeId) -> bool {
        match self.m.ty(t) {
            Type::CoopVec { .. } => true,
            Type::Array { elem, .. } => matches!(self.m.ty(elem), Type::Scalar(_)),
            _ => false,
        }
    }
    /// Whether cooperative vectors can be in the memory that a value names.
    fn is_place(&self, t: TypeId, written: bool) -> bool {
        match self.m.ty(t) {
            Type::ByteBuffer { access } | Type::StructuredBuffer { access, .. } => {
                !written || access.writes()
            }
            Type::Ptr { space, .. } => {
                space.is_device() || matches!(space, Space::Shared | Space::Storage)
            }
            _ => false,
        }
    }
    fn is_index(&self, t: TypeId) -> bool {
        matches!(self.m.ty(t), Type::Scalar(s) if s.is_int())
    }
    /// Whether a number of the host can name a value of this type: a resource, or a struct of its parts.
    fn is_named(&self, t: TypeId) -> bool {
        let is_resource = |t: TypeId| self.m.ty(t).is_resource();
        match self.m.ty(t) {
            Type::Struct(s) => {
                let mut parts = self.m.structs[s].fields.iter();
                parts.all(|f| is_resource(f.ty))
            }
            _ => is_resource(t),
        }
    }
    /// Whether a value is an address, which a number can hold. A text is that of its bytes, but only for a CPU.
    fn has_address(&self, t: TypeId) -> bool {
        self.is_pointer(t) || matches!(self.m.ty(t), Type::String)
    }
    /// Whether it is an address that a program can keep.
    fn is_pointer(&self, t: TypeId) -> bool {
        matches!(self.m.ty(t), Type::Ptr { space, .. } if space.is_device() || space == Space::Shared)
    }
    fn field(&self, t: TypeId, field: u32) -> Option<TypeId> {
        match self.m.ty(t) {
            Type::Struct(s) => self.m.structs[s].fields.get(field as usize).map(|f| f.ty),
            _ => None,
        }
    }
    /// Whether a texel can be read or written as this type: as its element, or as four components when a shader can write to the texture.
    fn is_texel(&mut self, t: &Texture, ty: TypeId) -> bool {
        let scalar = self.m.ty(t.elem).scalar();
        let four = scalar.map(|s| self.m.types.vector(s, 4));
        ty == t.elem || t.is_storage() && Some(ty) == four
    }
    fn sample(&mut self, i: &Inst, args: &[TypeId], results: &[TypeId]) -> Option<bool> {
        let Type::Texture(t) = self.m.ty(*args.first()?) else {
            return Some(false);
        };
        let s = Sample::from_bits(i.data);
        let mut at = 1;
        if !t.combined {
            // A program can use one that compares without a comparison, and the other way round, but only some targets can say this.
            if !matches!(self.m.ty(*args.get(at)?), Type::Sampler { .. }) {
                return Some(false);
            }
            at += 1;
        }
        let coord = shape(self.m.ty(*args.get(at)?))?;
        if !coord.scalar.is_float() || coord.cols.max(1) as u32 != t.coords() {
            return Some(false);
        }
        at += 1 + s.compare as usize;
        at += match s.level {
            Level::Bias | Level::Explicit => 1,
            Level::Gradient => 2,
            _ => 0,
        };
        at += s.offset as usize + 4 * s.offsets as usize + s.min_level as usize;
        let result = self.m.ty(*results.first()?);
        let shape_ok = match (i.op, s.compare) {
            (Op::TexGather, _) => result.width() == Some(4),
            (_, true) => result.width() == Some(1),
            _ => results[0] == t.elem,
        };
        Some(args.len() == at && results.len() == 1 + s.status as usize && shape_ok)
    }
}
