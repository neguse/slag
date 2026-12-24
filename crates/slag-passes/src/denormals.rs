//! Numbers close to zero, for a processor that keeps all of them although the program wants them to be zero.

use crate::facts::{Facts, Tables, split};
use slag_base::List;
use slag_ir::*;

/// Makes arithmetic take denormal numbers for zero, and give zero in their place.
///
/// Only what the program computes changes. Copies keep all bits, as on a GPU.
pub fn flush(m: &mut Module<Mono>, denormals: &Denormals) {
    if denormals.chosen().all(|(_, d)| d != Denormal::Flush) {
        return;
    }
    let (mut t, funcs) = split(m);
    for (_, f) in funcs.iter_mut() {
        let mut edit = Flush {
            t: &mut t,
            denormals,
        };
        f.body = Copier::run(&f.body, &mut edit);
    }
}

/// Whether the numbers go through arithmetic, and not from one place to another.
fn computes(op: Op) -> bool {
    use Op::*;
    op.is_arithmetic()
        || matches!(
            op,
            Cast | Eq
                | Ne
                | Lt
                | Le
                | Gt
                | Ge
                | Abs
                | Sign
                | Floor
                | Ceil
                | Round
                | Trunc
                | Sqrt
                | RSqrt
                | Exp
                | Exp2
                | Exp10
                | Log
                | Log2
                | Log10
                | Sin
                | Cos
                | Tan
                | Asin
                | Acos
                | Atan
                | Sinh
                | Cosh
                | Tanh
                | Asinh
                | Acosh
                | Atanh
                | Saturate
                | Pow
                | Atan2
                | Min
                | Max
                | Step
                | Ldexp
                | Clamp
                | Modf
                | Frexp
                | FaceForward
                | Inverse
        )
}

struct Flush<'a, 'b> {
    t: &'a mut Tables<'b>,
    denormals: &'a Denormals,
}

impl Flush<'_, '_> {
    /// The value with zeros where it has denormal numbers.
    fn flushed(&mut self, out: &mut Builder<Mono>, v: Val, ty: TypeId) -> Val {
        let t = self.t.types.get(ty);
        let Some(s) = t.scalar() else { return v };
        if self.denormals.of(s) != Denormal::Flush {
            return v;
        }
        let smallest = match s {
            Scalar::F16 => 0x0400,
            Scalar::F32 => f32::MIN_POSITIVE.to_bits() as u64,
            _ => f64::MIN_POSITIVE.to_bits(),
        };
        let one = Val::constant(self.t.consts.add(Const::Scalar(s, smallest)));
        let zero = Val::constant(self.t.consts.add(Const::Scalar(s, 0)));
        let bool = match t {
            Type::Scalar(_) => Type::Scalar(Scalar::Bool),
            Type::Vector(_, n) => Type::Vector(Scalar::Bool, n),
            Type::Matrix { rows, cols, .. } => {
                let row = self.t.types.vector(s, cols as u32);
                let mut all: List<Val> = List::new();
                for r in 0..rows as u32 {
                    let r = Facts::<Mono>::uint(self.t, r);
                    let old = out.val(Op::Elem, 0, &[v, r], row);
                    all.push(self.flushed(out, old, row));
                }
                return out.val(Op::Make, 0, &all, ty);
            }
            _ => return v,
        };
        let bool = self.t.types.add(bool);
        let mut each = |c: Val| match t {
            Type::Scalar(_) => c,
            _ => out.val(Op::Splat, 0, &[c], ty),
        };
        let (one, zero) = (each(one), each(zero));
        let size = out.val(Op::Abs, 0, &[v], ty);
        // A comparison with NaN is false, so it stays.
        let is_small = out.val(Op::Lt, 0, &[size, one], bool);
        // The product has the sign of the number.
        let nothing = out.val(Op::Mul, 0, &[v, zero], ty);
        out.val(Op::Select, 0, &[is_small, nothing, v], ty)
    }
}

impl Edit<Mono, Mono> for Flush<'_, '_> {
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
        if !computes(i.op) {
            return false;
        }
        let args = c.vals(c.src.args(id), self);
        let mut new: List<Val> = List::new();
        for a in args {
            let ty = Facts::<Mono>::ty_of(self.t, &c.out, a);
            new.push(self.flushed(&mut c.out, a, ty));
        }
        let types: List<TypeId> = i.results.iter().map(|v| c.src.values[v]).collect();
        let made = c.out.emit(i.op, i.data, &new, &types);
        c.out.set_flags(made, i.flags);
        for (k, old) in i.results.iter().enumerate() {
            let v = c.out.result(made, k);
            let v = self.flushed(&mut c.out, v, types[k]);
            c.map(old, v);
        }
        true
    }
}
