//! Writes instructions that a target lacks with others.
//!
//! [`RULES`] says which target lacks what. An emitter that cannot write some instruction gets a row here, and a function for it if there is none yet.
//! A replacement gives the same bits as the instruction, except where it computes with rounded numbers.

use crate::doubles;
use crate::facts::{Facts, Shape, Tables, split};
use crate::reduce;
use slag_base::{List, float, list};
use slag_ir::*;

/// The operands that a rule is about, by the scalar type of the first one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum On {
    All,
    /// Integers of 8, 16 or 64 bits.
    Unusual,
    /// Integers of 8 or 16 bits.
    Narrow,
    /// Integers of 64 bits.
    Wide,
    /// Matrices of floating-point numbers of 16 bits.
    HalfMatrix,
    /// Floating-point numbers of 64 bits.
    Double,
    /// The same for the second operand, too.
    Doubles,
    /// Numbers, with an integer that is no `int` as the second operand.
    ByOther,
    /// Integers, with a constant as the second operand that is zero in some component.
    ByZero,
    /// Integers, with a constant as the second operand that is not smaller than the width in some component.
    ByWidth,
}

/// Computes the results of an instruction from its operands.
pub(crate) type Write = fn(&mut Writer, &[Val]) -> List<Val>;

pub struct Rule {
    pub op: Op,
    pub on: On,
    pub langs: &'static [Lang],
    write: Write,
}

const fn rule(op: Op, on: On, langs: &'static [Lang], write: Write) -> Rule {
    Rule {
        op,
        on,
        langs,
        write,
    }
}

const D3D: &[Lang] = &[Lang::Hlsl, Lang::Dxil];
const HLSL: &[Lang] = &[Lang::Hlsl];
const TEXT: &[Lang] = &[Lang::Hlsl, Lang::Dxil, Lang::Metal, Lang::Wgsl];
const GLSL: &[Lang] = &[Lang::Glsl];
const KHRONOS: &[Lang] = &[Lang::Spirv, Lang::Glsl];
/// All that have numbers of 64 bits with a fraction.
const DOUBLES: &[Lang] = &[Lang::Spirv, Lang::Glsl, Lang::Hlsl, Lang::Dxil];
const WGSL: &[Lang] = &[Lang::Wgsl];
const ALL: &[Lang] = &[
    Lang::Spirv,
    Lang::Glsl,
    Lang::Hlsl,
    Lang::Dxil,
    Lang::Metal,
    Lang::Wgsl,
];

/// What targets lack. The first rule that fits is used, and its result is looked at again.
pub const RULES: &[Rule] = &[
    rule(Op::Inverse, On::All, TEXT, inverse),
    rule(Op::MulWide, On::Narrow, ALL, mul_wide_narrow),
    rule(Op::MulWide, On::Wide, ALL, mul_wide_64),
    // The result is open, but the language refuses the whole shader.
    rule(Op::Div, On::ByZero, WGSL, by_one),
    rule(Op::Rem, On::ByZero, WGSL, by_one),
    // The count is modulo the width, but in most languages such a shift is an error or has any result.
    rule(Op::Shl, On::ByWidth, ALL, shift_less),
    rule(Op::Shr, On::ByWidth, ALL, shift_less),
    rule(Op::BitFieldInsert, On::Unusual, D3D, insert_by_mask),
    rule(Op::BitFieldInsert, On::Unusual, GLSL, insert_by_mask),
    rule(Op::BitFieldExtract, On::Unusual, GLSL, extract_by_shifts),
    rule(Op::CountBits, On::Narrow, GLSL, count_narrow),
    rule(Op::CountBits, On::Wide, GLSL, count_64),
    rule(Op::ReverseBits, On::Narrow, GLSL, reverse_narrow),
    rule(Op::ReverseBits, On::Wide, GLSL, reverse_64),
    rule(Op::FirstBitLow, On::Narrow, GLSL, widened),
    rule(Op::FirstBitLow, On::Wide, GLSL, first_low_64),
    rule(Op::FirstBitHigh, On::Narrow, GLSL, widened),
    rule(Op::FirstBitHigh, On::Wide, GLSL, first_high_64),
    rule(Op::Ldexp, On::ByOther, ALL, by_int),
    // DXC ends with an internal error for the whole matrix, unless its types of 16 bits are turned on.
    rule(Op::Modf, On::HalfMatrix, HLSL, modf_by_rows),
    // DXC takes a `double` for these, and rounds it to a `float` first.
    rule(Op::Floor, On::Double, D3D, doubles::floor),
    rule(Op::Ceil, On::Double, D3D, doubles::ceil),
    rule(Op::Round, On::Double, D3D, doubles::round),
    rule(Op::Trunc, On::Double, D3D, doubles::trunc),
    rule(Op::Frac, On::Double, D3D, doubles::frac),
    rule(Op::Rem, On::Double, D3D, doubles::rem),
    rule(Op::Modf, On::Double, D3D, doubles::modf),
    rule(Op::Frexp, On::Double, D3D, doubles::frexp),
    rule(Op::Sqrt, On::Double, D3D, doubles::sqrt),
    rule(Op::RSqrt, On::Double, D3D, doubles::rsqrt),
    rule(Op::Length, On::Double, D3D, doubles::length),
    rule(Op::Distance, On::Double, D3D, doubles::distance),
    rule(Op::Normalize, On::Double, D3D, doubles::normalize),
    rule(Op::Refract, On::Double, D3D, doubles::refract),
    rule(Op::IsNan, On::Double, D3D, doubles::is_special),
    rule(Op::IsInf, On::Double, D3D, doubles::is_special),
    rule(Op::IsFinite, On::Double, D3D, doubles::is_special),
    rule(Op::Ldexp, On::Double, D3D, doubles::ldexp),
    // An exponent with a fraction is a function that nobody has for doubles, like the ones after it.
    rule(Op::Ldexp, On::Doubles, KHRONOS, doubles::ldexp),
    rule(Op::Exp2, On::Double, DOUBLES, doubles::exp2),
    rule(Op::Degrees, On::Double, DOUBLES, doubles::turned),
    rule(Op::Radians, On::Double, DOUBLES, doubles::turned),
    // The emitter of DXIL computes these from simpler ones for all numbers.
    rule(Op::Dot, On::Double, HLSL, doubles::dot),
    rule(Op::Cross, On::Double, HLSL, doubles::cross),
    rule(Op::Reflect, On::Double, HLSL, doubles::reflect),
    rule(Op::FaceForward, On::Double, HLSL, doubles::face_forward),
    rule(Op::Lerp, On::Double, HLSL, doubles::lerp),
    rule(Op::Step, On::Double, HLSL, doubles::step),
    rule(Op::SmoothStep, On::Double, HLSL, doubles::smooth_step),
    rule(Op::Determinant, On::Double, HLSL, whole_determinant),
];

/// Replaces the instructions of a body that the target lacks.
pub fn legalize_ops(m: &mut Module<Mono>, platform: &Platform) {
    let rules: List<&Rule> = RULES
        .iter()
        .filter(|r| r.langs.contains(&platform.lang))
        .collect();
    let (mut t, funcs) = split(m);
    for (_, f) in funcs.iter_mut() {
        // A replacement may itself contain what the target lacks, but only a simpler case of it.
        loop {
            let b = &f.body;
            let hit = b
                .insts
                .iter()
                .any(|(id, _)| find(&mut t, &rules, b, id).is_some());
            if !hit {
                break;
            }
            f.body = Copier::run(
                b,
                &mut Rewrite {
                    t: &mut t,
                    rules: &rules,
                },
            );
        }
    }
}

fn find<'a>(t: &mut Tables, rules: &[&'a Rule], b: &Body<Mono>, id: InstId) -> Option<&'a Rule> {
    let i = &b.insts[id];
    let mut fitting = rules.iter().filter(|r| r.op == i.op).peekable();
    fitting.peek()?;
    let v = *b.args(id).first()?;
    let ty = match v.as_value() {
        Some(v) => b.values[v],
        None => Facts::<Mono>::const_ty(t, v),
    };
    let scalar = t.types.get(ty).scalar()?;
    let bits = scalar.bits();
    let second = |t: &mut Tables| {
        let v = b.args(id)[1];
        let ty = v.as_value().map(|v| b.values[v]);
        let ty = ty.unwrap_or_else(|| Facts::<Mono>::const_ty(t, v));
        t.types.get(ty).scalar()
    };
    fitting.copied().find(|r| match r.on {
        On::All => true,
        On::ByZero => scalar.is_int() && has_zero(t, b.args(id)[1]),
        On::ByWidth => {
            let by = b.args(id)[1].as_const().and_then(|c| fold::numbers(t, c));
            by.is_some_and(|n| n.bits().iter().any(|k| *k >= bits as u64))
        }
        On::Unusual => bits != 32,
        On::Narrow => bits < 32,
        On::Wide => bits > 32,
        On::HalfMatrix => scalar == Scalar::F16 && matches!(t.types.get(ty), Type::Matrix { .. }),
        On::Double => scalar == Scalar::F64,
        On::Doubles => scalar == Scalar::F64 && second(t) == Some(scalar),
        On::ByOther => second(t).is_some_and(|s| s.is_int() && s != Scalar::I32),
    })
}

/// An exponent as an `int`, which is all that every language takes.
fn by_int(w: &mut Writer, args: &[Val]) -> List<Val> {
    let from = Facts::<Mono>::ty_of(w.t, w.out, args[1]);
    let s = w.scalar(from);
    let mut e = args[1];
    if s.bits() > 16 {
        // A larger one has the same result as this one.
        let most = w.number(1 << 16, from);
        e = w.op(Op::Min, &[e, most], from);
        if s.is_signed() {
            let least = w.number(-(1i64 << 16) as u64, from);
            e = w.op(Op::Max, &[e, least], from);
        }
    }
    let int = w.like(from, Scalar::I32);
    let e = w.op(Op::Cast, &[e], int);
    list![w.op(Op::Ldexp, &[args[0], e], w.to)]
}

/// Whether some component of a constant is zero, or open and therefore written as zero.
fn has_zero(t: &mut Tables, v: Val) -> bool {
    if v.as_value().is_some() {
        return false;
    }
    let ty = Facts::<Mono>::const_ty(t, v);
    let n = t.types.get(ty).width().unwrap_or(1);
    (0..n).any(|k| is_zero(t, v, n, k))
}

fn is_zero(t: &mut Tables, v: Val, n: u32, k: u32) -> bool {
    let part = match n {
        1 => Some(v),
        _ => Facts::<Mono>::part(t, v, k),
    };
    part.is_none_or(|v| Facts::<Mono>::number(t, v).is_none_or(|x| x == 0))
}

struct Rewrite<'a, 'b, 'c> {
    t: &'a mut Tables<'b>,
    rules: &'c [&'c Rule],
}

impl Edit<Mono, Mono> for Rewrite<'_, '_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, k: ConstId) -> Val {
        Val::constant(k)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let src = c.src;
        let Some(rule) = find(self.t, self.rules, src, id) else {
            return false;
        };
        let i = src.insts[id];
        let args = c.vals(src.args(id), self);
        let from = Facts::<Mono>::ty_of(self.t, &c.out, args[0]);
        let to = src.values[i.results.at(0)];
        let mut w = Writer {
            op: i.op,
            t: self.t,
            out: &mut c.out,
            from,
            to,
        };
        let results = (rule.write)(&mut w, &args);
        for (v, new) in i.results.iter().zip(results) {
            c.map(v, new);
        }
        true
    }
}

/// Appends instructions. Numbers in the shape of the operands are made from single ones.
pub(crate) struct Writer<'a, 'b> {
    pub op: Op,
    pub t: &'a mut Tables<'b>,
    pub out: &'a mut Builder<Mono>,
    /// The type of the first operand and that of the first result.
    pub from: TypeId,
    pub to: TypeId,
}

impl Writer<'_, '_> {
    pub fn op(&mut self, op: Op, args: &[Val], ty: TypeId) -> Val {
        reduce::val(self.t, self.out, op, 0, args, ty)
    }
    pub fn scalar(&self, ty: TypeId) -> Scalar {
        self.t
            .types
            .get(ty)
            .scalar()
            .expect("the operand is a number")
    }
    fn bits(&self) -> u32 {
        self.scalar(self.from).bits()
    }
    /// The type with other numbers in the same shape.
    pub fn like(&mut self, ty: TypeId, s: Scalar) -> TypeId {
        self.t.types.with_scalar(ty, s)
    }
    /// A number with a fraction, repeated for each component of the type.
    pub fn real(&mut self, x: f64, ty: TypeId) -> Val {
        let s = self.scalar(ty);
        let bits = match s {
            Scalar::F16 => float::to_f16_bits(x) as u64,
            Scalar::F32 => (x as f32).to_bits() as u64,
            _ => x.to_bits(),
        };
        let one = Val::constant(self.t.consts.add(Const::Scalar(s, bits)));
        self.repeated(one, ty)
    }
    /// The components of a vector, or the rows of a matrix, or the number itself.
    pub fn parts(&mut self, v: Val, ty: TypeId) -> List<Val> {
        let (part, n) = match Facts::<Mono>::shape(self.t, ty) {
            Shape::Vector(part, n) | Shape::Matrix(part, n) | Shape::Array(part, n) => (part, n),
            _ => return list![v],
        };
        let mut all = List::new();
        for k in 0..n {
            let k = Facts::<Mono>::uint(self.t, k);
            all.push(self.op(Op::Elem, &[v, k], part));
        }
        all
    }
    /// An integer, repeated for each component of the type.
    pub fn number(&mut self, n: u64, ty: TypeId) -> Val {
        let s = self.scalar(ty);
        let one = Val::constant(self.t.consts.add(Const::Scalar(s, s.wrap(n))));
        self.repeated(one, ty)
    }
    pub fn repeated(&mut self, v: Val, ty: TypeId) -> Val {
        match self.t.types.get(ty).width() {
            Some(1) => v,
            _ => self.op(Op::Splat, &[v], ty),
        }
    }
    /// A count or an offset, which is a single integer, in the shape and type of the operands.
    fn count(&mut self, v: Val, ty: TypeId) -> Val {
        let from = Facts::<Mono>::ty_of(self.t, self.out, v);
        if self.t.types.get(from).width() != Some(1) {
            return self.op(Op::Cast, &[v], ty);
        }
        let s = self.scalar(ty);
        let scalar = self.t.types.scalar(s);
        let v = self.op(Op::Cast, &[v], scalar);
        self.repeated(v, ty)
    }
    fn unsigned(&mut self, ty: TypeId) -> TypeId {
        let s = match self.scalar(ty) {
            Scalar::I8 => Scalar::U8,
            Scalar::I16 => Scalar::U16,
            Scalar::I32 => Scalar::U32,
            Scalar::I64 => Scalar::U64,
            s => s,
        };
        self.like(ty, s)
    }
    pub fn test(&mut self, op: Op, a: Val, b: Val, ty: TypeId) -> Val {
        let to = self.like(ty, Scalar::Bool);
        self.op(op, &[a, b], to)
    }
    /// The low and the high half of a 64-bit number, as `uint`.
    fn halves(&mut self, v: Val, ty: TypeId) -> [Val; 2] {
        let (u, half) = (self.unsigned(ty), self.like(ty, Scalar::U32));
        let v = self.op(Op::Cast, &[v], u);
        let n = self.number(32, u);
        let high = self.op(Op::Shr, &[v, n], u);
        [v, high].map(|v| self.op(Op::Cast, &[v], half))
    }
    /// The number with these halves.
    fn joined(&mut self, low: Val, high: Val, ty: TypeId) -> Val {
        let u = self.unsigned(ty);
        let [low, high] = [low, high].map(|v| self.op(Op::Cast, &[v], u));
        let n = self.number(32, u);
        let high = self.op(Op::Shl, &[high, n], u);
        let v = self.op(Op::BitOr, &[low, high], u);
        self.op(Op::Cast, &[v], ty)
    }
}

/// A division by a constant without zeros.
fn by_one(w: &mut Writer, args: &[Val]) -> List<Val> {
    let ty = w.from;
    let n = w.t.types.get(ty).width().unwrap_or(1);
    let s = w.scalar(ty);
    let one = w.t.types.scalar(s);
    let mut parts = List::new();
    for k in 0..n {
        parts.push(match is_zero(w.t, args[1], n, k) {
            true => w.number(1, one),
            false if n == 1 => args[1],
            false => Facts::<Mono>::part(w.t, args[1], k).expect("it is a known number"),
        });
    }
    let by = match n {
        1 => parts[0],
        _ => w.op(Op::Make, &parts, ty),
    };
    list![w.op(w.op, &[args[0], by], w.to)]
}

fn shift_less(w: &mut Writer, args: &[Val]) -> List<Val> {
    let by = Facts::<Mono>::const_ty(w.t, args[1]);
    let mask = w.number(w.bits() as u64 - 1, by);
    let by = w.op(Op::BitAnd, &[args[1], mask], by);
    list![w.op(w.op, &[args[0], by], w.to)]
}

/// The determinant or the inverse of a matrix, which may be an array of its rows.
pub fn by_minors(
    t: &mut Tables<'_>,
    out: &mut Builder<Mono>,
    op: Op,
    m: Val,
    from: TypeId,
    to: TypeId,
) -> Val {
    let mut w = Writer {
        op,
        t,
        out,
        from,
        to,
    };
    match op {
        Op::Determinant => whole_determinant(&mut w, &[m])[0],
        _ => inverse(&mut w, &[m])[0],
    }
}

/// The numbers of a matrix, and the type of a row.
fn entries(w: &mut Writer, m: Val) -> (List<List<Val>>, TypeId) {
    let (Shape::Matrix(row, _) | Shape::Array(row, _)) = Facts::<Mono>::shape(w.t, w.from) else {
        unreachable!("the instruction takes only matrices");
    };
    let rows = w.parts(m, w.from);
    let mut all = List::new();
    for line in rows {
        all.push(w.parts(line, row));
    }
    (all, row)
}

fn modf_by_rows(w: &mut Writer, args: &[Val]) -> List<Val> {
    let (mut fractions, mut wholes) = (List::new(), List::new());
    for row in w.parts(args[0], w.from) {
        let ty = Facts::<Mono>::ty_of(w.t, w.out, row);
        let i = w.out.emit(Op::Modf, 0, &[row], &[ty, ty]);
        let both = w.out.body().insts[i].results;
        fractions.push(Val::value(both.at(0)));
        wholes.push(Val::value(both.at(1)));
    }
    let matrix = w.to;
    list![
        w.op(Op::Make, &fractions, matrix),
        w.op(Op::Make, &wholes, matrix)
    ]
}

fn whole_determinant(w: &mut Writer, args: &[Val]) -> List<Val> {
    let (a, _) = entries(w, args[0]);
    let all: List<usize> = (0..a.len()).collect();
    list![determinant(w, &a, &all, &all, w.to)]
}

/// The inverse of a matrix from its minors.
fn inverse(w: &mut Writer, args: &[Val]) -> List<Val> {
    let (a, row) = entries(w, args[0]);
    let n = a.len();
    let s = w.scalar(row);
    let scalar = w.t.types.scalar(s);
    let all: List<usize> = (0..n).collect();
    let without = |k: usize| -> List<usize> { all.iter().copied().filter(|x| *x != k).collect() };
    // The entry at (r, c) is the minor without row c and column r.
    let mut lines: List<List<Val>> = List::new();
    for r in 0..n {
        let mut line = List::new();
        for c in 0..n {
            let m = determinant(w, &a, &without(c), &without(r), scalar);
            line.push(match (r + c) % 2 {
                0 => m,
                _ => w.op(Op::Neg, &[m], scalar),
            });
        }
        lines.push(line);
    }
    let mut det = w.op(Op::Mul, &[a[0][0], lines[0][0]], scalar);
    for k in 1..n {
        let p = w.op(Op::Mul, &[a[0][k], lines[k][0]], scalar);
        det = w.op(Op::Add, &[det, p], scalar);
    }
    let factor = w.op(Op::Rcp, &[det], scalar);
    let mut rows = List::new();
    for line in &lines {
        let mut parts = List::new();
        for &x in line {
            parts.push(w.op(Op::Mul, &[x, factor], scalar));
        }
        rows.push(match n {
            1 => parts[0],
            _ => w.op(Op::Make, &parts, row),
        });
    }
    list![w.op(Op::Make, &rows, w.to)]
}

/// The determinant of a part of a matrix, or of all of it.
fn determinant(w: &mut Writer, a: &[List<Val>], rows: &[usize], cols: &[usize], s: TypeId) -> Val {
    match rows {
        [] => w.real(1.0, s),
        [r] => a[*r][cols[0]],
        [first, rest @ ..] => {
            let mut sum = None;
            for (k, &c) in cols.iter().enumerate() {
                let others: List<usize> = cols.iter().copied().filter(|x| *x != c).collect();
                let m = determinant(w, a, rest, &others, s);
                let p = w.op(Op::Mul, &[a[*first][c], m], s);
                let op = if k % 2 == 0 { Op::Add } else { Op::Sub };
                sum = Some(match sum {
                    None => p,
                    Some(sum) => w.op(op, &[sum, p], s),
                });
            }
            sum.expect("there is a column")
        }
    }
}

/// The product fits into an integer of the next size.
fn mul_wide_narrow(w: &mut Writer, args: &[Val]) -> List<Val> {
    let signed = w.scalar(w.from).is_signed();
    let wide = w.like(w.from, if signed { Scalar::I32 } else { Scalar::U32 });
    let [a, b] = [args[0], args[1]].map(|v| w.op(Op::Cast, &[v], wide));
    let p = w.op(Op::Mul, &[a, b], wide);
    let bits = w.bits() as u64;
    let n = w.number(bits, wide);
    let high = w.op(Op::Shr, &[p, n], wide);
    [p, high].map(|v| w.op(Op::Cast, &[v], w.from)).into()
}

/// The high half from the products of the halves. A negative factor counts 2^64 too much.
fn mul_wide_64(w: &mut Writer, args: &[Val]) -> List<Val> {
    let u = w.unsigned(w.from);
    let [a, b] = [args[0], args[1]].map(|v| w.op(Op::Cast, &[v], u));
    let low = w.op(Op::Mul, &[a, b], u);
    let half = w.number(32, u);
    let mask = w.number(u32::MAX as u64, u);
    let [al, bl] = [a, b].map(|v| w.op(Op::BitAnd, &[v, mask], u));
    let [ah, bh] = [a, b].map(|v| w.op(Op::Shr, &[v, half], u));
    let ll = w.op(Op::Mul, &[al, bl], u);
    let lh = w.op(Op::Mul, &[al, bh], u);
    let hl = w.op(Op::Mul, &[ah, bl], u);
    let hh = w.op(Op::Mul, &[ah, bh], u);
    // None of these sums can be too large: a product of halves is at most 2^64 - 2^33 + 1.
    let carry = w.op(Op::Shr, &[ll, half], u);
    let middle = w.op(Op::Add, &[lh, carry], u);
    let part = w.op(Op::BitAnd, &[middle, mask], u);
    let other = w.op(Op::Add, &[hl, part], u);
    let [x, y] = [middle, other].map(|v| w.op(Op::Shr, &[v, half], u));
    let high = w.op(Op::Add, &[hh, x], u);
    let mut high = w.op(Op::Add, &[high, y], u);
    if w.scalar(w.from).is_signed() {
        let zero = w.number(0, w.from);
        let none = w.number(0, u);
        for (x, other) in [(args[0], b), (args[1], a)] {
            let negative = w.test(Op::Lt, x, zero, w.from);
            let excess = w.op(Op::Select, &[negative, other, none], u);
            high = w.op(Op::Sub, &[high, excess], u);
        }
    }
    [low, high].map(|v| w.op(Op::Cast, &[v], w.from)).into()
}

fn insert_by_mask(w: &mut Writer, args: &[Val]) -> List<Val> {
    let u = w.unsigned(w.from);
    let [base, insert] = [args[0], args[1]].map(|v| w.op(Op::Cast, &[v], u));
    let [offset, count] = [args[2], args[3]].map(|v| w.count(v, u));
    let (zero, ones) = (w.number(0, u), w.number(u64::MAX, u));
    let width = w.number(w.bits() as u64, u);
    // A shift by the whole width would shift by nothing, so no bits at all are a case of their own.
    let left = w.op(Op::Sub, &[width, count], u);
    let some = w.op(Op::Shr, &[ones, left], u);
    let empty = w.test(Op::Eq, count, zero, u);
    let mask = w.op(Op::Select, &[empty, zero, some], u);
    let mask = w.op(Op::Shl, &[mask, offset], u);
    let bits = w.op(Op::Shl, &[insert, offset], u);
    let bits = w.op(Op::BitAnd, &[bits, mask], u);
    let not = w.op(Op::BitNot, &[mask], u);
    let rest = w.op(Op::BitAnd, &[base, not], u);
    let v = w.op(Op::BitOr, &[rest, bits], u);
    list![w.op(Op::Cast, &[v], w.to)]
}

fn extract_by_shifts(w: &mut Writer, args: &[Val]) -> List<Val> {
    let ty = w.from;
    let [offset, count] = [args[1], args[2]].map(|v| w.count(v, ty));
    let zero = w.number(0, ty);
    let width = w.number(w.bits() as u64, ty);
    let right = w.op(Op::Sub, &[width, count], ty);
    let left = w.op(Op::Sub, &[right, offset], ty);
    let v = w.op(Op::Shl, &[args[0], left], ty);
    let v = w.op(Op::Shr, &[v, right], ty);
    let empty = w.test(Op::Eq, count, zero, ty);
    list![w.op(Op::Select, &[empty, zero, v], ty)]
}

/// The operand as a 32-bit integer without the sign, which would add bits.
fn plain(w: &mut Writer, v: Val) -> (Val, TypeId) {
    let u = w.unsigned(w.from);
    let wide = w.like(w.from, Scalar::U32);
    let v = w.op(Op::Cast, &[v], u);
    (w.op(Op::Cast, &[v], wide), wide)
}

fn count_narrow(w: &mut Writer, args: &[Val]) -> List<Val> {
    let (v, wide) = plain(w, args[0]);
    let n = w.op(Op::CountBits, &[v], wide);
    list![w.op(Op::Cast, &[n], w.to)]
}

fn count_64(w: &mut Writer, args: &[Val]) -> List<Val> {
    let half = w.like(w.from, Scalar::U32);
    let [low, high] = w
        .halves(args[0], w.from)
        .map(|v| w.op(Op::CountBits, &[v], half));
    let n = w.op(Op::Add, &[low, high], half);
    list![w.op(Op::Cast, &[n], w.to)]
}

fn reverse_narrow(w: &mut Writer, args: &[Val]) -> List<Val> {
    let (v, wide) = plain(w, args[0]);
    let v = w.op(Op::ReverseBits, &[v], wide);
    let n = w.number(32 - w.bits() as u64, wide);
    let v = w.op(Op::Shr, &[v, n], wide);
    list![w.op(Op::Cast, &[v], w.to)]
}

fn reverse_64(w: &mut Writer, args: &[Val]) -> List<Val> {
    let half = w.like(w.from, Scalar::U32);
    let [low, high] = w
        .halves(args[0], w.from)
        .map(|v| w.op(Op::ReverseBits, &[v], half));
    list![w.joined(high, low, w.to)]
}

/// The place of a bit does not change when a number gets wider. Only the sign has to be kept.
fn widened(w: &mut Writer, args: &[Val]) -> List<Val> {
    let signed = w.scalar(w.from).is_signed();
    let wide = w.like(w.from, if signed { Scalar::I32 } else { Scalar::U32 });
    let v = w.op(Op::Cast, &[args[0]], wide);
    let v = w.op(w.op, &[v], wide);
    list![w.op(Op::Cast, &[v], w.to)]
}

fn first_low_64(w: &mut Writer, args: &[Val]) -> List<Val> {
    let [low, high] = w.halves(args[0], w.from);
    first_64(w, low, high, 0)
}

fn first_high_64(w: &mut Writer, args: &[Val]) -> List<Val> {
    let mut v = args[0];
    if w.scalar(w.from).is_signed() {
        // The highest bit that differs from the sign.
        let n = w.number(63, w.from);
        let sign = w.op(Op::Shr, &[v, n], w.from);
        v = w.op(Op::BitXor, &[v, sign], w.from);
    }
    let [low, high] = w.halves(v, w.from);
    first_64(w, high, low, 32)
}

/// Looks into one half first and into the other when the first is empty. `offset` is the place of the first half.
fn first_64(w: &mut Writer, first: Val, second: Val, offset: u64) -> List<Val> {
    let half = w.like(w.from, Scalar::U32);
    let (zero, none) = (w.number(0, half), w.number(u64::MAX, half));
    let [x, y] = [first, second].map(|v| w.op(w.op, &[v], half));
    let [x, y] = [(x, offset), (y, 32 - offset)].map(|(v, n)| {
        let n = w.number(n, half);
        w.op(Op::Add, &[v, n], half)
    });
    let [first, second] = [first, second].map(|v| w.test(Op::Eq, v, zero, half));
    let y = w.op(Op::Select, &[second, none, y], half);
    let v = w.op(Op::Select, &[first, y, x], half);
    // All ones means that there is no bit, in every type of result.
    let signed = w.like(w.from, Scalar::I32);
    let v = w.op(Op::Cast, &[v], signed);
    list![w.op(Op::Cast, &[v], w.to)]
}
