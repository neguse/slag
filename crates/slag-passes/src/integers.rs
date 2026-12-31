//! Calculations with integers that the next compiler would get wrong.
//!
//! In Slang an integer that gets too large wraps.
//! In the languages that come from C++ that must not happen to a signed one, and their compilers count on it: to them `i + 1 > i` is always true.
//! GLSL, SPIR-V and WGSL say that the numbers wrap, but what turns them into Metal's language still writes some of them as they are.
//! Unsigned integers have the same bits and wrap everywhere, so the calculation is done with those.
//! The compilers think so only about single numbers, and calculate with vectors as Slang does.
//!
//! Metal's compiler divides with floats.
//! When it knows the number that is divided and that lies less than 129 below 2 to the 32nd, it rounds it up to that power, and the result is wrong.
//! It finds such numbers behind variables, calls and loops that end early, so every division that might get one is written without it.

use crate::facts::{Facts, Tables, split};
use crate::ranges::{self, Range, Ranges};
use crate::reduce;
use slag_base::{List, Map, Table};
use slag_ir::*;

/// The numbers that must not be divided when the compiler knows them.
const ROUNDED: Range = Range::new(0xffff_ff80, 0xffff_ffff);

/// Rewrites the calculations that can get too large, and the divisions. This has to come after everything that finds constants, because the constants tell which ones need it.
pub fn settle(m: &mut Module<Mono>, platform: &Platform) {
    let lang = platform.lang;
    let (mut t, funcs) = split(m);
    for (_, f) in funcs.iter_mut() {
        let b = &f.body;
        if !b.insts.ids().any(|id| is_asked(b, &t, id, lang)) {
            continue;
        }
        let mut found = Map::new();
        ranges::walk(b, &t, &mut |r, id| {
            if is_asked(b, r.tables(), id, lang) && is_risky(b, r, id) {
                let args = b.args(id).iter().take(2);
                let has_sign = args.map(|&v| r.of(v).is_none_or(|r| r.least < 0));
                found.insert(id, has_sign.collect());
            }
        });
        if !found.is_empty() {
            let mut edit = Rewrite {
                signed: signed(b, &t, &found),
                t: &mut t,
                found,
                unsigned: Map::new(),
            };
            f.body = Copier::run(b, &mut edit);
        }
    }
}

/// The values that something needs with their signs. All others can stay unsigned from one calculation to the next.
fn signed(b: &Body<Mono>, t: &Tables, found: &Map<InstId, List<bool>>) -> Table<ValueId, bool> {
    let mut out = Table::new();
    out.resize(b.values.len(), false);
    for &r in b.order.as_slice() {
        let i = b.insts[r];
        let is_unsigned = match i.op {
            Op::Cast => b.result(r).is_some_and(|v| {
                let ty = t.types.get(b.values[v]);
                ty.scalar().is_some_and(Scalar::is_unsigned)
            }),
            Op::Div | Op::Rem => false,
            _ => found.contains_key(&r),
        };
        if !is_unsigned {
            for v in b.args(r).iter().filter_map(|a| a.as_value()) {
                out[v] = true;
            }
        }
    }
    out
}

/// Whether the target's compiler gets this wrong for some numbers.
fn is_asked(b: &Body<Mono>, t: &Tables, id: InstId, lang: Lang) -> bool {
    let i = b.insts[id];
    let Some(ty) = b.result(id).map(|v| t.types.get(b.values[v])) else {
        return false;
    };
    // WGSL has no such integers, and the message about them must not speak of a type that nobody wrote.
    if lang == Lang::Wgsl && ty.scalar().is_some_and(|s| s.bits() == 64) {
        return false;
    }
    let is_single = match ty {
        Type::Scalar(Scalar::I32 | Scalar::I64) => true,
        // C++ calculates with 32 bits and cuts the result, and Apple's compiler does so even where a product needs more than 31 of them.
        // HLSL has no such step, so to DXC a small sum never gets too large either.
        Type::Scalar(Scalar::I16) => lang == Lang::Hlsl,
        _ => false,
    };
    let becomes_metal = matches!(lang, Lang::Metal | Lang::Spirv | Lang::Glsl);
    match i.op {
        Op::Add | Op::Sub | Op::Mul | Op::Neg => is_single && (becomes_metal || lang == Lang::Hlsl),
        // Direct3D has an instruction for it, and that one wraps.
        Op::Mad => is_single && becomes_metal,
        Op::Dot => is_single && (becomes_metal || lang == Lang::Wgsl),
        Op::Div | Op::Rem => {
            let is_wide = matches!(ty.scalar(), Some(Scalar::U32 | Scalar::U64 | Scalar::I64));
            let is_known = b.args(id)[1].as_value().is_none();
            is_wide && !is_known && (becomes_metal || lang == Lang::Wgsl)
        }
        _ => false,
    }
}

/// Whether such numbers can come here.
fn is_risky(b: &Body<Mono>, r: &Ranges, id: InstId) -> bool {
    let (op, args) = (b.insts[id].op, b.args(id));
    let t = r.tables();
    let ty = b.result(id).map(|v| t.types.get(b.values[v]));
    let s = ty.and_then(Type::scalar);
    let Some((s, all)) = s.and_then(|s| Some((s, Range::of(s)?))) else {
        return false;
    };
    let mut of = [all; 3];
    for (o, &v) in of.iter_mut().zip(args) {
        *o = r.of(v).unwrap_or(all);
    }
    if matches!(op, Op::Div | Op::Rem) {
        let below = Range::new(-ROUNDED.most, -ROUNDED.least);
        return of[0].meets(ROUNDED) || of[0].meets(below);
    }
    let fits = |r: Option<Range>| r.filter(|r| r.is_in(all));
    let result = match op {
        Op::Dot => fits(ranges::exact(Op::Mul, &of[..2], s.bits())).map(|one| {
            // The sum grows with every product.
            let n = match args[0].as_value().map(|v| t.types.get(b.values[v])) {
                Some(Type::Vector(_, n)) => n as i128,
                _ => 4,
            };
            Range::new((one.least * n).min(0), (one.most * n).max(0))
        }),
        Op::Mad => fits(ranges::exact(Op::Mul, &of[..2], s.bits()))
            .and_then(|one| ranges::exact(Op::Add, &[one, of[2]], s.bits())),
        _ => ranges::exact(op, &of[..args.len().min(3)], s.bits()),
    };
    fits(result).is_none()
}

struct Rewrite<'a, 'b> {
    t: &'a mut Tables<'b>,
    /// The instructions, each with whether its first operands can be negative.
    found: Map<InstId, List<bool>>,
    /// The old values that something needs with their signs.
    signed: Table<ValueId, bool>,
    /// The unsigned integer that each new signed one is made from.
    unsigned: Map<Val, Val>,
}

type C<'c, 'a> = &'c mut Copier<'a, Mono, Mono>;

impl Rewrite<'_, '_> {
    fn op(&mut self, c: C, op: Op, args: &[Val], ty: TypeId) -> Val {
        reduce::val(self.t, &mut c.out, op, 0, args, ty)
    }
    /// A type with as many numbers as another one.
    fn like(&mut self, ty: TypeId, s: Scalar) -> TypeId {
        self.t.types.with_scalar(ty, s)
    }
    /// The same number in every component.
    fn every(&mut self, ty: TypeId, n: u64) -> Val {
        let len = match self.t.types.get(ty) {
            Type::Vector(_, n) => n as usize,
            _ => 1,
        };
        let bits: List<u64> = (0..len).map(|_| n).collect();
        Val::constant(fold::constant(self.t, ty, &bits))
    }

    /// The unsigned integers with the same bits as an operand.
    fn operand(&mut self, c: C, old: Val) -> Val {
        let v = c.val(old, self);
        let Some(old) = old.as_value().filter(|&v| !self.signed[v]) else {
            return self.unsigned(c, v);
        };
        // Nobody needs the signed number, so its name goes to the unsigned one.
        let Some(u) = self.unsigned_before(c, v) else {
            return self.unsigned(c, v);
        };
        if let (Some(&name), Some(u)) = (c.src.names.get(&old), u.as_value())
            && !c.out.body().names.contains_key(&u)
        {
            c.out.name(Val::value(u), name);
        }
        u
    }
    /// The unsigned number that a signed one was made from.
    fn unsigned_before(&mut self, c: C, v: Val) -> Option<Val> {
        if let Some(&u) = self.unsigned.get(&v) {
            return Some(u);
        }
        let ty = self.t.ty_of(&c.out, v);
        let s = self.t.types.get(ty).scalar()?;
        let ty = self.like(ty, s.unsigned());
        let from = self.cast_from(c, v)?;
        (self.t.ty_of(&c.out, from) == ty).then_some(from)
    }
    fn unsigned(&mut self, c: C, v: Val) -> Val {
        let ty = self.t.ty_of(&c.out, v);
        let Some(s) = self.t.types.get(ty).scalar() else {
            return v;
        };
        let ty = self.like(ty, s.unsigned());
        // A number that never had a sign needs no way through a signed one, but the names of the source say more than a short way.
        let has_name = (v.as_value()).is_some_and(|v| c.out.body().names.contains_key(&v));
        let from = self.cast_from(c, v).filter(|&from| {
            let ty = self.t.ty_of(&c.out, from);
            let s = self.t.types.get(ty).scalar();
            !has_name && s.is_some_and(|s| s.is_unsigned() || s == Scalar::Bool)
        });
        self.op(c, Op::Cast, &[from.unwrap_or(v)], ty)
    }
    fn cast_from(&self, c: C, v: Val) -> Option<Val> {
        let b = c.out.body();
        let made = c.out.def(v).filter(|&d| b.insts[d].op == Op::Cast)?;
        Some(b.args(made)[0])
    }

    /// An unsigned number, or where the condition holds what has to be added to it for zero.
    fn turned(&mut self, c: C, u: Val, is_turned: Option<Val>) -> Val {
        let Some(is_turned) = is_turned else { return u };
        let ty = self.t.ty_of(&c.out, u);
        let other = self.op(c, Op::Neg, &[u], ty);
        self.op(c, Op::Select, &[is_turned, other, u], ty)
    }

    /// Divides, or tells what is left over. The numbers are single ones or vectors of 32 bits.
    fn divide(&mut self, c: C, op: Op, [a, b]: [Val; 2], has_sign: &[bool]) -> Val {
        let ty = self.t.ty_of(&c.out, a);
        match self.t.types.get(ty).scalar() {
            Some(Scalar::I64) => {
                // Without the signs there is only one kind of numbers to avoid.
                let zero = self.every(ty, 0);
                let bool = self.like(ty, Scalar::Bool);
                let signs = [(a, has_sign[0]), (b, has_sign[1])];
                let [x, y] =
                    signs.map(|(v, has)| has.then(|| self.op(c, Op::Lt, &[v, zero], bool)));
                let sign = match (op, x, y) {
                    (Op::Div, Some(x), Some(y)) => Some(self.op(c, Op::Ne, &[x, y], bool)),
                    (Op::Div, x, y) => x.or(y),
                    _ => x,
                };
                let [a, b] = [(a, x), (b, y)].map(|(v, is_turned)| {
                    let u = self.unsigned(c, v);
                    self.turned(c, u, is_turned)
                });
                let v = self.divide(c, op, [a, b], &[]);
                let v = self.turned(c, v, sign);
                self.op(c, Op::Cast, &[v], ty)
            }
            Some(Scalar::U64) => {
                // The compiler divides numbers of 32 bits when it finds out that both are small. Then this is what counts.
                let (small, bool) = (self.like(ty, Scalar::U32), self.like(ty, Scalar::Bool));
                let [zero, half] = [0, 32].map(|n| self.every(ty, n));
                let both = self.op(c, Op::BitOr, &[a, b], ty);
                let high = self.op(c, Op::Shr, &[both, half], ty);
                let is_small = self.op(c, Op::Eq, &[high, zero], bool);
                let large = self.op(c, op, &[a, b], ty);
                let [a, b] = [a, b].map(|v| self.op(c, Op::Cast, &[v], small));
                // Nothing may be divided by zero, even where nobody needs the result.
                let one = self.every(small, 1);
                let b = self.op(c, Op::Max, &[b, one], small);
                let v = self.divide(c, op, [a, b], &[]);
                let v = self.op(c, Op::Cast, &[v], ty);
                self.op(c, Op::Select, &[is_small, v, large], ty)
            }
            _ => {
                // Half of a number is always small enough. What its double leaves over holds the divisor once at most.
                let one = self.every(ty, 1);
                let half = self.op(c, Op::Shr, &[a, one], ty);
                let half = self.op(c, Op::Div, &[half, b], ty);
                let times = self.op(c, Op::Shl, &[half, one], ty);
                let taken = self.op(c, Op::Mul, &[times, b], ty);
                let rest = self.op(c, Op::Sub, &[a, taken], ty);
                let bool = self.like(ty, Scalar::Bool);
                let more = self.op(c, Op::Ge, &[rest, b], bool);
                let more = self.op(c, Op::Cast, &[more], ty);
                if op == Op::Div {
                    return self.op(c, Op::Add, &[times, more], ty);
                }
                let taken = self.op(c, Op::Mul, &[b, more], ty);
                self.op(c, Op::Sub, &[rest, taken], ty)
            }
        }
    }
    /// Divides vectors of 64 bits one component after the other, because only a single condition can choose.
    fn divide_all(&mut self, c: C, op: Op, of: [Val; 2], has_sign: &[bool]) -> Val {
        let ty = self.t.ty_of(&c.out, of[0]);
        match self.t.types.get(ty) {
            Type::Vector(s, n) if s.bits() == 64 => {
                let one = self.t.types.scalar(s);
                let parts: List<Val> = (0..n as u32)
                    .map(|k| {
                        let of = of.map(|v| {
                            let k = Swizzle::new(&[k]).0;
                            reduce::val(self.t, &mut c.out, Op::Swizzle, k, &[v], one)
                        });
                        self.divide(c, op, of, has_sign)
                    })
                    .collect();
                self.op(c, Op::Make, &parts, ty)
            }
            _ => self.divide(c, op, of, has_sign),
        }
    }
}

impl Edit<Mono, Mono> for Rewrite<'_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let i = c.src.insts[id];
        let Some(old) = i.results.first() else {
            return false;
        };
        let ty = c.src.values[old];
        if i.op == Op::Cast {
            // The number is there already without its sign.
            let from = c.src.args(id)[0];
            if from.as_value().is_none_or(|v| self.signed[v]) {
                return false;
            }
            let v = c.val(from, self);
            let u = self.unsigned.get(&v).copied();
            let u = u.filter(|&u| self.t.ty_of(&c.out, u) == ty);
            if let Some(u) = u {
                c.map(old, u);
            }
            return u.is_some();
        }
        let Some(has_sign) = self.found.get(&id).cloned() else {
            return false;
        };
        c.out.loc = i.loc;
        c.out.flags = i.flags;
        let args = c.src.args(id);
        if matches!(i.op, Op::Div | Op::Rem) {
            let of = [args[0], args[1]].map(|v| c.val(v, self));
            let v = self.divide_all(c, i.op, of, &has_sign);
            c.map(old, v);
            return true;
        }
        let args: List<Val> = args.iter().map(|&v| self.operand(c, v)).collect();
        let s = self.t.types.get(ty).scalar().map(Scalar::unsigned);
        let of = self.t.types.scalar(s.unwrap_or(Scalar::U32));
        let u = reduce::val(self.t, &mut c.out, i.op, i.data, &args, of);
        let v = self.op(c, Op::Cast, &[u], ty);
        self.unsigned.insert(v, u);
        c.map(old, v);
        true
    }
}
