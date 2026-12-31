//! Follows pointers to buffers, `groupshared` and `static` variables back to the place that they point to.
//!
//! A GPU has addresses as numbers only for the memory of the device.
//! The address of any other place is a value of the source language, but no value of the target.
//! So every use of such a pointer becomes a use of its place, and the pointer vanishes.
//!
//! What a pointer leads to has to be known before the program runs, except for the indices on the way.
//! Where the flow of control joins, only these indices are left of the pointer, and the address is made again from them.
//! The function that takes an address and the one that follows it have to be the same, so [`wants_inlining`] says which calls have to go before.

use crate::asm::Foreign;
use crate::facts::{Facts, Tables, split};
use crate::shown;
use slag_base::{Code, Diag, Diags, List, Loc, Names, Range, Severity, Span, Table};
use slag_ir::*;

/// What no target but Metal has, and what to do instead.
pub(crate) const KEPT: (&str, &str) = (
    "a pointer to a buffer element or a variable that is kept in memory or leads to several of them on this target",
    "keep an index into the buffer instead of the pointer",
);

fn is_device(t: Type) -> bool {
    matches!(t, Type::Ptr { space, .. } if space.is_device())
}

/// Whether some function makes such a pointer, chooses one or keeps one. In all other programs the pass has nothing to do.
pub fn are_needed(m: &Module<Mono>) -> bool {
    let is_shared = |t: Type| matches!(t, Type::Ptr { space, .. } if space == Space::Shared);
    let has_shared = m.types.iter().any(|(_, t)| is_shared(t));
    let holds = |t: TypeId| contains(&m.types, &m.structs, t, is_shared);
    let keeps = |(id, t): (TypeId, Type)| match t {
        Type::Struct(_) | Type::Array { .. } => holds(id),
        Type::Ptr { to, .. } => holds(to),
        _ => false,
    };
    if has_shared && m.types.iter().any(keeps) {
        return true;
    }
    m.funcs.iter().any(|(_, f)| {
        let b = &f.body;
        let is_place = |v: &Val| match v.as_value() {
            Some(v) => !is_device(m.types.get(b.values[v])),
            // The address of a global. A null pointer costs only the time that the pass takes.
            None => true,
        };
        let any_shared = |vs: Range<ValueId>| {
            has_shared && vs.iter().any(|v| is_shared(m.types.get(b.values[v])))
        };
        b.order.as_slice().iter().any(|&i| match b.insts[i].op {
            Op::PtrCast | Op::PtrOffset | Op::PtrToInt => b.args(i).first().is_some_and(is_place),
            Op::Asm | Op::Native | Op::NativeRead => b.insts[i].results.iter().any(|v| {
                let ty = m.types.get(b.values[v]);
                matches!(ty, Type::Ptr { .. }) && !is_device(ty)
            }),
            // A step from a variable to a part of it is no value of the source.
            Op::FieldPtr | Op::ElemPtr => false,
            _ => {
                let mut regions = b.insts[i].regions.iter();
                any_shared(b.insts[i].results) || regions.any(|r| any_shared(b.regions[r].params))
            }
        })
    })
}

/// Whether a function takes or returns something that may be such a pointer.
pub fn wants_inlining(m: &Module<Mono>, f: FuncId) -> bool {
    let f = &m.funcs[f];
    let holds = |t: TypeId| holds_pointers(&m.types, &m.structs, t);
    let mut params = f.body.params().iter().map(|v| f.body.values[v]);
    holds(f.result) || params.any(holds)
}

/// Reports what is done with a pointer to a variable that nothing has set, or that is null. Each function gets one report.
///
/// Only Metal has a number for such a pointer. Everywhere else a pointer is its place, and here there is none.
pub fn check_unset(m: &Module<Mono>, order: &[FuncId], names: &Names, diags: &mut Diags) {
    let leads_nowhere = |v: &Val| match v.as_const().map(|c| m.consts.get(c)) {
        Some(Const::Zero(t) | Const::Undef(t)) => {
            matches!(m.types.get(*t), Type::Ptr { space, .. } if !space.is_device())
        }
        _ => false,
    };
    for &f in order {
        let b = &m.funcs[f].body;
        // Such an operand of code of the target can stand for its type.
        let is_wrong = |i: InstId| {
            let mut all = b.args(i).iter().enumerate();
            all.any(|(k, v)| {
                let code = || Foreign::of(names, &b.insts[i]);
                leads_nowhere(v) && !code().is_some_and(|c| c.takes_type(k as u32))
            })
        };
        if !b.order.as_slice().iter().any(|&i| is_wrong(i)) {
            continue;
        }
        if let Some(i) = b.walk().into_iter().find(|&i| is_wrong(i)) {
            let what = "the pointer that is used here leads to no variable";
            let at = Span::at(b.insts[i].loc, 1);
            let d = Diag::new(Severity::Error, Code::UNSUPPORTED, at, what);
            diags.push(d.help("give it the address of a variable first"));
        }
    }
}

/// Replaces the pointers by their places in all functions.
///
/// `has_addresses` says that the target has addresses of `groupshared` memory.
/// Then one can stay the address of something of another type, which is no place in the variable.
pub fn follow(m: &mut Module<Mono>, order: &[FuncId], has_addresses: bool, diags: &mut Diags) {
    let (mut t, funcs) = split(m);
    for &f in order {
        let b = &funcs[f].body;
        let mut addresses = Table::new();
        addresses.resize(b.values.len(), false);
        if has_addresses {
            note_addresses(&t, b, &mut addresses);
        }
        let origins = Analysis::run(&mut t, b, &addresses);
        let mut places = Table::new();
        places.resize(b.values.len(), None);
        let mut joins = Table::new();
        joins.resize(b.insts.len(), false);
        let (mut homes, mut around) = (Table::new(), Table::new());
        homes.resize(b.values.len(), None);
        around.resize(b.insts.len(), None);
        let mut open: List<(RegionId, Option<InstId>)> = List::from([(b.root, None)]);
        while let Some((region, owner)) = open.pop() {
            for v in b.regions[region].params.iter().filter(|_| owner.is_some()) {
                homes[v] = Some(region);
            }
            for &i in b.insts_of(region) {
                around[i] = Some((region, owner));
                for v in b.insts[i].results.iter() {
                    homes[v] = Some(region);
                }
                open.extend(b.insts[i].regions.iter().map(|r| (r, Some(i))));
            }
        }
        let mut edit = Follow {
            t: &mut t,
            diags,
            origins,
            numbers: places.clone(),
            places,
            joins,
            homes,
            around,
            needed: shown::needed(b),
            addresses,
            has_mixed: false,
        };
        let new = Copier::run(b, &mut edit);
        funcs[f].body = new;
    }
}

/// One step from a variable or a parameter to a place in it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Step {
    Field(u32),
    /// To an element. The index is not a part of this.
    Index,
    /// To an element of a structured buffer.
    Element,
    /// To what is in a constant buffer.
    Contents,
    /// From the place of a resource to the resource.
    Resource,
}

/// Where an address or a resource comes from, as far as it is known before the program runs.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Origin {
    /// Nothing has been stored yet.
    Nothing,
    /// The null pointer.
    Null,
    /// An address in the memory of the device, or something that is no address.
    Number,
    /// What the steps lead to from this value of the old body.
    Place(Val, List<Step>),
    /// It depends on the run whether this is a place or an address of the device.
    Mixed,
    /// It depends on the run, or nothing is known.
    Several,
}

impl Origin {
    fn then(self, step: Step) -> Origin {
        match self {
            Origin::Place(root, mut steps) => {
                steps.push(step);
                Origin::Place(root, steps)
            }
            o => o,
        }
    }
    fn join(&self, other: &Origin) -> Origin {
        match (self, other) {
            (Origin::Nothing, o) | (o, Origin::Nothing) => o.clone(),
            (a, b) if a == b => a.clone(),
            (Origin::Null, Origin::Number) | (Origin::Number, Origin::Null) => Origin::Number,
            (Origin::Mixed, _) | (_, Origin::Mixed) => Origin::Mixed,
            (Origin::Place(..), Origin::Number) | (Origin::Number, Origin::Place(..)) => {
                Origin::Mixed
            }
            _ => Origin::Several,
        }
    }
}

/// Finds the pointers to something of another type than the `groupshared` variable that they lead into, and all steps from these.
fn note_addresses(t: &Tables, b: &Body<Mono>, addresses: &mut Table<ValueId, bool>) {
    let shared = |ty: TypeId| match t.types.get(ty) {
        Type::Ptr {
            to,
            space: Space::Shared,
        } => Some(to),
        _ => None,
    };
    let target = |v: Val| match (v.as_value(), v.as_const().map(|c| t.consts.get(c))) {
        (Some(v), _) => shared(b.values[v]),
        (_, Some(&Const::Global(g))) => match t.globals[g].space {
            Space::Shared => Some(t.globals[g].ty),
            _ => None,
        },
        _ => None,
    };
    for i in b.walk() {
        let Some(v) = b.insts[i].results.first() else {
            continue;
        };
        addresses[v] = match (b.insts[i].op, b.args(i)) {
            (Op::PtrCast, &[from]) => match (target(from), shared(b.values[v])) {
                (Some(from), Some(to)) => from != to,
                _ => false,
            },
            (Op::PtrOffset, &[from, _]) => from.as_value().is_some_and(|v| addresses[v]),
            _ => false,
        };
    }
}

struct Analysis<'a, 'b, 'c> {
    t: &'a mut Tables<'b>,
    b: &'c Body<Mono>,
    addresses: &'c Table<ValueId, bool>,
    origins: Table<ValueId, Origin>,
    changed: bool,
}

impl Analysis<'_, '_, '_> {
    fn run(
        t: &mut Tables,
        b: &Body<Mono>,
        addresses: &Table<ValueId, bool>,
    ) -> Table<ValueId, Origin> {
        let mut origins = Table::new();
        for (_, &ty) in b.values.iter() {
            let ty = t.types.get(ty);
            let leads = matches!(ty, Type::Ptr { .. }) || ty.is_resource();
            origins.push(match leads {
                true => Origin::Nothing,
                false => Origin::Number,
            });
        }
        for v in b.params().iter() {
            origins[v] = match is_device(t.types.get(b.values[v])) {
                true => Origin::Number,
                false => Origin::Place(Val::value(v), List::new()),
            };
        }
        let mut a = Analysis {
            t,
            b,
            addresses,
            origins,
            changed: true,
        };
        let order = b.walk();
        // Values only ever move down the list of origins, so this ends.
        while a.changed {
            a.changed = false;
            for &i in &order {
                a.inst(i);
            }
        }
        a.origins
    }
    fn of(&mut self, v: Val) -> Origin {
        if let Some(v) = v.as_value() {
            return self.origins[v].clone();
        }
        let c = v.as_const().expect("an operand is a value or a constant");
        match self.t.consts.get(c) {
            Const::Global(_) => Origin::Place(v, List::new()),
            Const::Undef(_) => Origin::Nothing,
            Const::Zero(_) => Origin::Null,
            _ => Origin::Number,
        }
    }
    fn join(&mut self, v: ValueId, new: Origin) {
        let joined = self.origins[v].join(&new);
        if self.origins[v] != joined {
            self.origins[v] = joined;
            self.changed = true;
        }
    }
    fn inst(&mut self, id: InstId) {
        let b = self.b;
        let i = &b.insts[id];
        let args = b.args(id);
        if let Some(to) = target(b, id) {
            for (v, &a) in to.iter().zip(args) {
                let new = self.of(a);
                self.join(v, new);
            }
            return;
        }
        let Some(v) = i.results.first().filter(|_| !i.op.has_regions()) else {
            return;
        };
        if self.origins[v] == Origin::Number {
            return;
        }
        let ty = self.t.types.get(b.values[v]);
        let new = match i.op {
            // Only the code of the target knows where its result leads, so the result itself is the place.
            Op::Var | Op::Asm | Op::Native | Op::NativeRead => {
                Origin::Place(Val::value(v), List::new())
            }
            Op::FieldPtr => self.of(args[0]).then(Step::Field(i.data)),
            Op::ElemPtr => self.of(args[0]).then(Step::Index),
            Op::BufPtr => self.of(args[0]).then(Step::Element),
            Op::ConstPtr => self.of(args[0]).then(Step::Contents),
            Op::Load if ty.is_resource() => match self.of(args[0]) {
                // Nothing changes a parameter, so the resource can be read from it again.
                Origin::Place(root, steps) if is_parameter(self.t, root) => {
                    Origin::Place(root, steps).then(Step::Resource)
                }
                _ => Origin::Place(Val::value(v), List::new()),
            },
            _ if ty.is_resource() => Origin::Place(Val::value(v), List::new()),
            // The steps to the variable do not lead to it.
            _ if self.addresses[v] => Origin::Place(Val::value(v), List::new()),
            Op::PtrCast | Op::PtrOffset => self.of(args[0]),
            Op::Select => {
                let (a, b) = (self.of(args[1]), self.of(args[2]));
                a.join(&b)
            }
            _ if is_device(ty) => Origin::Number,
            _ => Origin::Several,
        };
        self.join(v, new);
    }
}

fn is_parameter(t: &Tables, v: Val) -> bool {
    let c = v.as_const().map(|c| t.consts.get(c));
    matches!(c, Some(Const::Global(g)) if t.globals[*g].kind == GlobalKind::Param)
}

/// The values that an instruction gives its arguments to when it goes somewhere else.
pub fn target(b: &Body<Mono>, id: InstId) -> Option<Range<ValueId>> {
    let i = &b.insts[id];
    let region = |of: &Inst, k| b.regions[of.regions.at(k)].params;
    Some(match i.op {
        Op::Break => b.insts[InstId(i.data)].results,
        Op::Continue => region(&b.insts[InstId(i.data)], 1),
        Op::Next => region(&b.insts[InstId(i.data)], 0),
        Op::Loop => region(i, 0),
        _ => return None,
    })
}

struct Follow<'a, 'b> {
    t: &'a mut Tables<'b>,
    diags: &'a mut Diags,
    origins: Table<ValueId, Origin>,
    /// The place in the new body for each pointer of the old one that stands for one.
    places: Table<ValueId, Option<Val>>,
    /// The place for each value of the old body that is the address of one as a number.
    numbers: Table<ValueId, Option<Val>>,
    /// The constructs with such pointers among their parameters or results.
    joins: Table<InstId, bool>,
    /// The region that a value of the old body belongs to.
    homes: Table<ValueId, Option<RegionId>>,
    /// The region that an instruction of the old body is in, and the instruction with that region.
    around: Table<InstId, Option<(RegionId, Option<InstId>)>>,
    /// The values that the program needs. A debugger may show others, too.
    needed: Table<ValueId, bool>,
    /// The pointers of the old body that stay addresses in `groupshared` memory.
    addresses: Table<ValueId, bool>,
    /// The function has a pointer to several kinds of memory, which has been reported.
    has_mixed: bool,
}

type C<'x, 'y> = &'x mut Copier<'y, Mono, Mono>;

impl Follow<'_, '_> {
    fn place(&self, v: Val) -> Option<Val> {
        self.places[v.as_value()?]
    }
    fn ty_of(&mut self, c: C, v: Val) -> TypeId {
        Facts::<Mono>::ty_of(self.t, &c.out, v)
    }
    fn is_place(&mut self, c: C, v: Val) -> bool {
        let ty = self.ty_of(c, v);
        !is_device(self.t.types.get(ty))
    }
    fn undef(&mut self, ty: TypeId) -> Val {
        Facts::<Mono>::undef(self.t, ty)
    }
    fn number(&self, v: Val) -> Option<u64> {
        Facts::<Mono>::number(self.t, v)
    }
    /// Notes the place of an old value. The value itself must not be used any more.
    fn set(&mut self, c: C, old: ValueId, place: Val) {
        self.places[old] = Some(place);
        let none = self.undef(c.src.values[old]);
        c.map(old, none);
    }
    fn unsupported(&mut self, loc: Loc, what: &str, help: &str) {
        self.diags
            .push(Diag::unsupported(Span::at(loc, 1), what, help));
    }
    /// An index as a number of 32 bits. These wrap around, so a step back works too.
    fn unsigned(&mut self, c: C, v: Val) -> Val {
        let uint = Facts::<Mono>::uint_ty(self.t);
        match self.ty_of(c, v) == uint {
            true => v,
            false => c.out.val(Op::Cast, 0, &[v], uint),
        }
    }
    /// The same place seen as an element of its array, moved by `by` elements.
    fn moved(&mut self, c: C, place: Val, by: Val) -> Option<Val> {
        if self.number(by) == Some(0) {
            return Some(place);
        }
        let def = c.out.def(place)?;
        let body = c.out.body();
        let op = body.insts[def].op;
        if !matches!(op, Op::ElemPtr | Op::BufPtr) {
            return None;
        }
        let (base, index) = (body.args(def)[0], body.args(def)[1]);
        let (index, by) = (self.unsigned(c, index), self.unsigned(c, by));
        let uint = Facts::<Mono>::uint_ty(self.t);
        let sum = c.out.val(Op::Add, 0, &[index, by], uint);
        let ty = self.ty_of(c, place);
        Some(c.out.val(op, 0, &[base, sum], ty))
    }

    // Joins.

    /// Whether only the indices are left of this parameter or result.
    fn is_joined(&self, b: &Body<Mono>, v: ValueId) -> bool {
        self.t.types.get(b.values[v]).is_source_pointer()
            && matches!(self.origins[v], Origin::Place(..))
    }
    fn indices(&self, v: ValueId) -> usize {
        match &self.origins[v] {
            Origin::Place(_, steps) => steps.iter().filter(|s| has_index(**s)).count(),
            _ => 0,
        }
    }
    /// The new types of the parameters or results of a construct.
    fn types(&mut self, b: &Body<Mono>, vs: Range<ValueId>) -> List<TypeId> {
        let uint = Facts::<Mono>::uint_ty(self.t);
        let mut out = List::new();
        for v in vs.iter() {
            match self.is_joined(b, v) {
                true => out.extend((0..self.indices(v)).map(|_| uint)),
                false => out.push(b.values[v]),
            }
        }
        out
    }
    /// What an instruction passes on to these parameters or results.
    fn arguments(&mut self, c: C, vs: &[Val], to: Range<ValueId>) -> List<Val> {
        let mut out = List::new();
        for (&v, to) in vs.iter().zip(to.iter()) {
            if !self.is_joined(c.src, to) {
                out.push(c.val(v, self));
                continue;
            }
            let Origin::Place(_, steps) = self.origins[to].clone() else {
                unreachable!("only places are joined by their indices");
            };
            // An address of a `groupshared` variable has the type of a pointer already.
            let place = self.place(v).unwrap_or_else(|| c.val(v, self));
            let has_none = Facts::<Mono>::is_undef(self.t, place);
            let all = self.indices_of(c, place, &steps).unwrap_or_else(|| {
                if !has_none {
                    self.refuse(c.out.loc, false);
                }
                let uint = Facts::<Mono>::uint_ty(self.t);
                (0..self.indices(to)).map(|_| self.undef(uint)).collect()
            });
            for k in all {
                let k = self.unsigned(c, k);
                out.push(k);
            }
        }
        out
    }
    /// The last step to a place of the new body: where it comes from, the step and the index.
    fn last_step(&self, b: &Builder<Mono>, place: Val) -> Option<(Val, Step, Option<Val>)> {
        let body = b.body();
        let def = b.def(place)?;
        let args = body.args(def);
        Some(match body.insts[def].op {
            Op::ElemPtr => (args[0], Step::Index, Some(args[1])),
            Op::BufPtr => (args[0], Step::Element, Some(args[1])),
            Op::FieldPtr => (args[0], Step::Field(body.insts[def].data), None),
            Op::ConstPtr => (args[0], Step::Contents, None),
            Op::Load => {
                let mut root = args[0];
                while let Some(def) = b.def(root) {
                    if !matches!(body.insts[def].op, Op::ElemPtr | Op::FieldPtr) {
                        return None;
                    }
                    root = body.args(def)[0];
                }
                if !is_parameter(self.t, root) {
                    return None;
                }
                (args[0], Step::Resource, None)
            }
            _ => return None,
        })
    }
    /// The indices on the way to a place of the new body, if the way to it ends with these steps.
    fn indices_of(&self, c: C, place: Val, steps: &[Step]) -> Option<List<Val>> {
        let mut out = List::new();
        let mut at = place;
        for wanted in steps.iter().rev() {
            let (from, step, index) = self.last_step(&c.out, at)?;
            if step != *wanted {
                return None;
            }
            out.extend(index);
            at = from;
        }
        out.reverse();
        Some(out)
    }
    /// Makes the addresses for joined parameters or results from their indices.
    fn assign(&mut self, c: C, old: Range<ValueId>, new: Range<ValueId>) {
        let mut given = new.iter().map(Val::value);
        for v in old.iter() {
            if !self.is_joined(c.src, v) {
                let new = given.next().expect("other values keep their number");
                c.map(v, new);
                continue;
            }
            let n = self.indices(v);
            let indices: List<Val> = given.by_ref().take(n).collect();
            let place = self.rebuilt(c, v, &indices);
            self.set(c, v, place);
        }
    }
    fn rebuilt(&mut self, c: C, v: ValueId, indices: &[Val]) -> Val {
        let Origin::Place(root, steps) = self.origins[v].clone() else {
            unreachable!("only places are made again");
        };
        let mut indices = indices.iter();
        let mut at = c.val(root, self);
        for s in steps {
            let ty = self.ty_of(c, at);
            let types = &mut *self.t.types;
            let (op, data, to) = match (s, types.get(ty)) {
                (Step::Resource, Type::Ptr { to, .. }) => (Op::Load, 0, to),
                (
                    Step::Contents,
                    Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. },
                ) => (Op::ConstPtr, 0, types.ptr(elem, Space::Uniform)),
                (Step::Contents, Type::StructuredBuffer { elem, .. }) => {
                    (Op::ConstPtr, 0, types.ptr(elem, Space::Storage))
                }
                (Step::Element, Type::StructuredBuffer { elem, .. }) => {
                    (Op::BufPtr, 0, types.ptr(elem, Space::Storage))
                }
                (Step::Field(k), Type::Ptr { to, space }) => {
                    let Type::Struct(s) = types.get(to) else {
                        unreachable!("only structs have fields");
                    };
                    let ty = self.t.structs[s].fields[k as usize].ty;
                    (Op::FieldPtr, k, types.ptr(ty, space))
                }
                (Step::Index, Type::Ptr { to, space }) => {
                    let elem = match types.get(to) {
                        Type::Array { elem, .. }
                        | Type::LateArray { elem, .. }
                        | Type::RuntimeArray { elem, .. } => elem,
                        Type::Vector(s, _) => types.scalar(s),
                        Type::Matrix { scalar, cols, .. } => types.vector(scalar, cols as u32),
                        t => unreachable!("{t:?} has no elements"),
                    };
                    (Op::ElemPtr, 0, types.ptr(elem, space))
                }
                (s, t) => unreachable!("{s:?} does not lead out of {t:?}"),
            };
            at = match has_index(s) {
                true => {
                    let k = *indices.next().expect("each such step has an index");
                    c.out.val(op, data, &[at, k], to)
                }
                false => c.out.val(op, data, &[at], to),
            };
        }
        at
    }
    /// Copies a construct whose parameters or results change.
    fn construct(&mut self, c: C, id: InstId) {
        let src = c.src;
        let i = src.insts[id];
        self.joins[id] = true;
        let results = self.types(src, i.results);
        let new = match i.op {
            Op::Loop => {
                let to = src.regions[i.regions.at(0)].params;
                let args = self.arguments(c, src.args(id), to);
                c.out.begin(Op::Loop, i.data, &args, 2, &results)
            }
            Op::Switch => {
                let cases: List<(&[Val], bool)> = src
                    .cases_of(id)
                    .iter()
                    .map(|c| (src.args.slice(c.values), c.default))
                    .collect();
                let on = c.val(src.args(id)[0], self);
                c.out.begin_switch(on, &cases, &results)
            }
            op => {
                let args = c.vals(src.args(id), self);
                c.out.begin(op, i.data, &args, i.regions.len(), &results)
            }
        };
        c.out.set_flags(new, i.flags);
        c.map_target(id, new);
        for (k, r) in i.regions.iter().enumerate() {
            let params = src.regions[r].params;
            let tys = self.types(src, params);
            let opened = c.out.open(new, k, &tys);
            self.assign(c, params, opened);
            c.region_insts(r, self);
            c.out.close();
        }
        let made = c.out.results(new);
        self.assign(c, i.results, made);
    }

    // Comparisons.

    /// Answers a comparison of addresses as numbers. Gives `None` when the answer is not known, or when it is no answer but a number.
    fn compared(&mut self, c: C, op: Op, args: &[Val], ty: TypeId) -> Option<Val> {
        let flag = Facts::<Mono>::bool_ty(self.t);
        if ty != flag {
            return None;
        }
        let of = |x: &Self, v: &Val| v.as_value().and_then(|v| x.numbers[v]);
        let known = |x: &mut Self, answer: bool| {
            let answer = Const::Scalar(Scalar::Bool, answer as u64);
            Some(Val::constant(x.t.consts.add(answer)))
        };
        // A place is never at zero.
        if op == Op::Cast {
            return known(self, true);
        }
        let [left, right] = args else {
            return None;
        };
        let (a, b) = match (of(self, left), of(self, right)) {
            (Some(a), Some(b)) => (a, b),
            (Some(_), None) if self.number(*right) == Some(0) => {
                return known(self, matches!(op, Op::Ne | Op::Gt | Op::Ge));
            }
            (None, Some(_)) if self.number(*left) == Some(0) => {
                return known(self, matches!(op, Op::Ne | Op::Lt | Op::Le));
            }
            _ => return None,
        };
        let (mut from, mut to) = (a, b);
        // The first index that is found is the innermost, which decides when all others are equal.
        let mut inner = None;
        while from != to {
            let (x, s, i) = self.last_step(&c.out, from)?;
            let (y, t, j) = self.last_step(&c.out, to)?;
            if s != t || inner.is_some() && i != j {
                return None;
            }
            inner = inner.or(i.zip(j));
            (from, to) = (x, y);
        }
        let Some((x, y)) = inner else {
            return known(self, matches!(op, Op::Eq | Op::Le | Op::Ge));
        };
        let (x, y) = (self.unsigned(c, x), self.unsigned(c, y));
        Some(c.out.val(op, 0, &[x, y], flag))
    }

    /// Reports a pointer that would have to be a value of the target.
    fn refuse(&mut self, loc: Loc, is_mixed: bool) {
        // Whatever else is made of such a pointer is wrong for the same reason.
        if self.has_mixed {
            return;
        }
        if is_mixed {
            self.has_mixed = true;
            let d = Diag::error(
                58003,
                Span::at(loc, 1),
                "a pointer leads to a buffer or a variable in one case and to the memory of the device in another",
            );
            self.diags.push(d.help(
                "use a variable of its own for each kind of pointer, or follow the pointer before the cases meet",
            ));
            return;
        }
        self.unsupported(loc, KEPT.0, KEPT.1);
    }
    /// Whether a value of the old body can be used after this construct.
    fn is_visible(&self, root: Val, construct: InstId) -> bool {
        let Some(v) = root.as_value() else {
            return true;
        };
        // Parameters of the function are in no region.
        let Some(home) = self.homes[v] else {
            return true;
        };
        let mut at = self.around[construct];
        while let Some((region, outer)) = at {
            if region == home {
                return true;
            }
            at = outer.and_then(|i| self.around[i]);
        }
        false
    }
    /// Reports parameters and results that are pointers to more than one place.
    fn refuse_joins(&mut self, b: &Body<Mono>, id: InstId) {
        let i = &b.insts[id];
        let mut own: List<ValueId> = i.results.iter().collect();
        for r in i.regions.iter() {
            own.extend(b.regions[r].params.iter());
        }
        for v in own {
            let is_shared = !is_device(self.t.types.get(b.values[v]));
            if !self.t.types.get(b.values[v]).is_source_pointer() || !self.needed[v] {
                continue;
            }
            match self.origins[v] {
                Origin::Mixed => self.refuse(i.loc, true),
                Origin::Several => self.refuse(i.loc, false),
                Origin::Number | Origin::Null if is_shared => self.refuse(i.loc, false),
                Origin::Place(root, _) if !self.is_visible(root, id) => self.refuse(i.loc, false),
                _ => continue,
            }
            return;
        }
    }
}

fn has_index(s: Step) -> bool {
    matches!(s, Step::Index | Step::Element)
}

impl Edit<Mono, Mono> for Follow<'_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: C, id: InstId) -> bool {
        let src = c.src;
        let i = src.insts[id];
        let args = src.args(id);
        let result = i.results.first();
        let first = args.first().and_then(|a| self.place(*a));
        if i.op.has_regions() {
            self.refuse_joins(src, id);
            let mut own = i.results.iter();
            let mut any = own.any(|v| self.is_joined(src, v));
            for r in i.regions.iter() {
                let mut params = src.regions[r].params.iter();
                any |= params.any(|v| self.is_joined(src, v));
            }
            if any {
                self.construct(c, id);
            }
            return any;
        }
        if let Some(to) = target(src, id)
            && self.joins[InstId(i.data)]
        {
            let args = self.arguments(c, args, to);
            let target = c.target(InstId(i.data));
            c.out.jump(i.op, target, &args);
            return true;
        }
        match i.op {
            _ if result.is_some_and(|v| self.addresses[v]) => {
                let v = result.expect("the guard has seen it");
                let mut new = c.vals(args, self);
                new[0] = first.unwrap_or(new[0]);
                let new = c.out.val(i.op, i.data, &new, src.values[v]);
                c.map(v, new);
                true
            }
            Op::PtrCast | Op::PtrOffset => {
                let v = result.expect("a pointer is a result");
                let place = first.unwrap_or_else(|| c.val(args[0], self));
                if !self.is_place(c, place) {
                    return false;
                }
                let new = match i.op {
                    Op::PtrOffset => {
                        let by = c.val(args[1], self);
                        self.moved(c, place, by).ok_or(
                            "a step from the address of something that is not an element of an array or a buffer",
                        )
                    }
                    _ => {
                        let from = self.ty_of(c, place);
                        let from = Facts::<Mono>::pointee(self.t, from);
                        match from == Facts::<Mono>::pointee(self.t, src.values[v]) {
                            true => Ok(place),
                            false => Err("a buffer element or a variable as one of another type"),
                        }
                    }
                };
                let new = new.unwrap_or_else(|what| {
                    self.unsupported(i.loc, what, "keep an index instead of the pointer");
                    place
                });
                self.set(c, v, new);
                true
            }
            Op::FieldPtr | Op::ElemPtr if first.is_some() => {
                let v = result.expect("an address is a result");
                let place = first.expect("the guard has found it");
                let to = Facts::<Mono>::pointee(self.t, src.values[v]);
                let ty = self.ty_of(c, place);
                let Type::Ptr { space, .. } = self.t.types.get(ty) else {
                    unreachable!("a place has an address");
                };
                let ty = self.t.types.ptr(to, space);
                let mut new = c.vals(args, self);
                new[0] = place;
                let new = c.out.val(i.op, i.data, &new, ty);
                self.set(c, v, new);
                true
            }
            Op::Select
                if result.is_some_and(|v| self.t.types.get(src.values[v]).is_source_pointer()) =>
            {
                let v = result.expect("the guard has seen it");
                if !matches!(self.origins[v], Origin::Place(..)) {
                    let is_mixed = self.origins[v] == Origin::Mixed;
                    if is_mixed || self.origins[v] == Origin::Several {
                        self.refuse(i.loc, is_mixed);
                    }
                    return false;
                }
                let uint = Facts::<Mono>::uint_ty(self.t);
                let one = Range::new(v.0, v.0 + 1);
                let (a, b) = (
                    self.arguments(c, &args[1..2], one),
                    self.arguments(c, &args[2..3], one),
                );
                let on = c.val(args[0], self);
                let each = a.iter().zip(&b);
                let indices: List<Val> = each
                    .map(|(a, b)| c.out.val(Op::Select, 0, &[on, *a, *b], uint))
                    .collect();
                let place = self.rebuilt(c, v, &indices);
                self.set(c, v, place);
                true
            }
            Op::Load | Op::Store | Op::StoreSwizzle | Op::Atomic if first.is_some() => {
                if args[1..].iter().any(|a| self.place(*a).is_some()) {
                    self.refuse(i.loc, false);
                }
                let mut new = c.vals(args, self);
                new[0] = first.expect("the guard has found it");
                let results: List<TypeId> = i.results.iter().map(|v| src.values[v]).collect();
                let new = c.out.emit(i.op, i.data, &new, &results);
                c.out.set_flags(new, i.flags);
                for (k, v) in i.results.iter().enumerate() {
                    let new = c.out.result(new, k);
                    c.map(v, new);
                }
                true
            }
            Op::PtrToInt => {
                let v = result.expect("a conversion has a result");
                let place = first.unwrap_or_else(|| c.val(args[0], self));
                if !self.is_place(c, place) {
                    return false;
                }
                self.numbers[v] = Some(place);
                let none = self.undef(src.values[v]);
                c.map(v, none);
                true
            }
            _ => {
                let has_number =
                    |x: &Self, a: &Val| a.as_value().is_some_and(|v| x.numbers[v].is_some());
                let has_place = |a: &Val| self.place(*a).is_some() || has_number(self, a);
                let is_told = i.op == Op::Tell || result.is_some_and(|v| !self.needed[v]);
                if is_told && args.iter().any(has_place) {
                    // Such an address is no number that a debugger could show.
                    for v in i.results.iter() {
                        let none = self.undef(src.values[v]);
                        c.map(v, none);
                    }
                    return true;
                }
                if args.iter().any(|a| has_number(self, a)) {
                    let ty = result.map(|v| src.values[v]);
                    if let (Some(v), Some(ty)) = (result, ty)
                        && let Some(new) = self.compared(c, i.op, args, ty)
                    {
                        c.map(v, new);
                        return true;
                    }
                    let (what, help) = match ty == Some(Facts::<Mono>::bool_ty(self.t)) {
                        true => (
                            "a comparison of pointers into different places on this target",
                            "compare indices instead of pointers",
                        ),
                        false => (
                            "the address of a buffer element or a variable as a number on this target",
                            "use an index instead of the address",
                        ),
                    };
                    self.unsupported(i.loc, what, help);
                    for v in i.results.iter() {
                        let none = self.undef(src.values[v]);
                        c.map(v, none);
                    }
                    return true;
                }
                if args.iter().any(|a| self.place(*a).is_some()) {
                    self.refuse(i.loc, false);
                }
                false
            }
        }
    }
}
