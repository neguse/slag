//! Keeps WGSL from computing what it would refuse.
//!
//! WGSL computes an expression of constants before the shader runs.
//! It then refuses the whole shader when the result is not a finite number, or when the constants do not fit together.
//! Every other target computes such an expression like any other, so one of the constants takes the way through a variable.

use crate::facts::{Facts, Tables, split};
use crate::fold;
use slag_base::List;
use slag_ir::*;

/// Hides constants from the target. Passes that simplify code would undo this, so it runs after them.
pub fn hide_constants(m: &mut Module<Mono>, platform: &Platform) {
    if platform.lang != Lang::Wgsl {
        return;
    }
    let (mut t, funcs) = split(m);
    for (_, f) in funcs.iter_mut() {
        let b = &f.body;
        if b.insts.ids().any(|id| hidden(&mut t, b, id).is_some()) {
            f.body = Copier::run(b, &mut Hide(&mut t));
        }
    }
}

/// The operand that must not be a constant.
fn hidden(t: &mut Tables, b: &Body<Mono>, id: InstId) -> Option<usize> {
    let i = &b.insts[id];
    let result = b.values[i.results.first()?];
    let is_number = |t: &Tables, ty: TypeId| {
        let ty = t.types.get(ty);
        ty.width().is_some() || matches!(ty, Type::Matrix { .. })
    };
    let builds = matches!(
        i.op,
        Op::Make | Op::Splat | Op::Elem | Op::Swizzle | Op::Select | Op::Load
    );
    if i.op.effect() != Effect::Pure || builds || !is_number(t, result) {
        return None;
    }
    let args = b.args(id);
    let known = |t: &Tables, k: usize| fold::numbers(t, args[k].as_const()?);
    if !args.is_empty() && (0..args.len()).all(|k| known(t, k).is_some()) {
        return Some(0);
    }
    // These have conditions about some of their operands alone.
    match i.op {
        Op::Clamp | Op::SmoothStep => {
            let (low, test) = match i.op {
                Op::Clamp => (1, Op::Le),
                _ => (0, Op::Lt),
            };
            let limits = &args[low..low + 2];
            if limits.iter().any(|v| v.as_value().is_some()) {
                return None;
            }
            let n = t.types.get(result).width()?;
            let answer = t.types.vector(Scalar::Bool, n);
            let ordered = fold::instruction(t, test, 0, limits, answer);
            let ordered = ordered.and_then(|v| Facts::<Mono>::number(t, v));
            (ordered != Some(1)).then_some(low)
        }
        Op::BitFieldExtract | Op::BitFieldInsert => {
            let at = args.len() - 2;
            let (offset, count) = (known(t, at)?.bits()[0], known(t, at + 1)?.bits()[0]);
            let width = t.types.get(result).scalar()?.bits() as u64;
            (offset.saturating_add(count) > width).then_some(at)
        }
        Op::Ldexp => known(t, 1).map(|_| 1),
        _ => None,
    }
}

struct Hide<'a, 'b>(&'a mut Tables<'b>);

impl Edit<Mono, Mono> for Hide<'_, '_> {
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
        let Some(k) = hidden(self.0, src, id) else {
            return false;
        };
        let i = src.insts[id];
        let mut args = c.vals(src.args(id), self);
        let ty = Facts::<Mono>::const_ty(self.0, args[k]);
        let ptr = Facts::<Mono>::local(self.0, ty);
        let var = c.out.val(Op::Var, 0, &[], ptr);
        c.out.emit(Op::Store, 0, &[var, args[k]], &[]);
        args[k] = c.out.val(Op::Load, 0, &[var], ty);
        let types: List<TypeId> = i.results.iter().map(|v| src.values[v]).collect();
        let new = c.out.emit(i.op, i.data, &args, &types);
        c.out.set_flags(new, i.flags);
        for (n, v) in i.results.iter().enumerate() {
            let value = c.out.result(new, n);
            c.map(v, value);
        }
        true
    }
}
