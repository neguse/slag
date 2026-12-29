//! Writes operations over the threads of a wave with others, where a target knows them only for some types and operands.

use crate::facts::{Facts, Tables, split};
use crate::reduce;
use slag_base::{Code, Diag, Diags, Severity, Span, text};
use slag_ir::*;

/// A cluster of a size that there is not.
const NO_CLUSTER: Code = Code::own(518);

/// Warns about clusters of a size that Vulkan does not know. What the threads of such a cluster get is undefined, and GLSL refuses to compile it.
pub fn check(m: &Module<Mono>, funcs: &[FuncId], diags: &mut Diags) {
    for &f in funcs {
        let b = &m.funcs[f].body;
        for &i in b.order.as_slice() {
            let inst = &b.insts[i];
            if inst.op != Op::Wave {
                continue;
            }
            let at = match Wave::from_bits(inst.data) {
                Wave::Rotate => 2,
                w if w.combination().is_some() => 1,
                _ => continue,
            };
            // A set of threads is a vector in the same place.
            let size = b.args(i).get(at).and_then(|v| v.as_const());
            let Some(Const::Scalar(_, n)) = size.map(|c| m.consts.get(c)) else {
                continue;
            };
            if !n.is_power_of_two() {
                // Whoever writes -1 does not know it as a large number.
                let what = text!("a cluster of {} threads has an undefined result", *n as i32);
                let d = Diag::new(Severity::Warning, NO_CLUSTER, Span::at(inst.loc, 1), what);
                diags.push(d.help("use a power of two that is no larger than a wave"));
            }
        }
    }
}

/// Which numbers go between the threads when the target cannot take those of the program.
///
/// Whatever a thread gives comes back unchanged, and joining bits gives the same as before.
fn instead(lang: Lang, w: Wave, s: Scalar) -> Option<Scalar> {
    use Wave::*;
    let is_whole = matches!(w, And | Or | Xor);
    let joins_bits = w
        .combination()
        .is_some_and(|c| matches!(c.with, Op::BitAnd | Op::BitOr | Op::BitXor));
    // These ask for a truth value, and all others hand on what they get.
    let asks = matches!(
        w,
        AnyTrue | AllTrue | Ballot | CountTrue | PrefixCountTrue | QuadAny | QuadAll
    );
    match (lang, s) {
        (Lang::Metal | Lang::Wgsl, Scalar::Bool) if !asks => Some(Scalar::U32),
        (Lang::Hlsl, Scalar::U32 | Scalar::U64) => None,
        (Lang::Hlsl, Scalar::I64) if is_whole => Some(Scalar::U64),
        (Lang::Hlsl, _) if is_whole => Some(Scalar::U32),
        (Lang::Dxil, Scalar::Bool) if joins_bits => Some(Scalar::U32),
        _ => None,
    }
}

/// Whether the number of a thread in its quad has to be known when the shader is compiled.
fn wants_known_lane(platform: &Platform) -> bool {
    match platform.lang {
        Lang::Glsl | Lang::Wgsl => true,
        Lang::Spirv => !platform.allows((1, 5)),
        _ => false,
    }
}

enum Way {
    /// Converts the value of each thread, and the result back.
    Through(Scalar),
    /// Reads all four threads of a quad and chooses.
    ReadAll,
}

/// Replaces the operations that the target does not have for their operands.
pub fn settle(m: &mut Module<Mono>, platform: &Platform) {
    let (mut t, funcs) = split(m);
    for (_, f) in funcs.iter_mut() {
        let b = &f.body;
        let mut edit = Rewrite {
            t: &mut t,
            platform,
        };
        if b.insts.iter().any(|(id, _)| edit.way(b, id).is_some()) {
            f.body = Copier::run(b, &mut edit);
        }
    }
}

struct Rewrite<'a, 'b> {
    t: &'a mut Tables<'b>,
    platform: &'a Platform,
}

impl Rewrite<'_, '_> {
    fn way(&mut self, b: &Body<Mono>, id: InstId) -> Option<Way> {
        let i = &b.insts[id];
        if i.op != Op::Wave {
            return None;
        }
        let w = Wave::from_bits(i.data);
        let args = b.args(id);
        let value = *args.first()?;
        let ty = match value.as_value() {
            Some(v) => b.values[v],
            None => Facts::<Mono>::const_ty(self.t, value),
        };
        let s = self.t.types.get(ty).scalar()?;
        if let Some(s) = instead(self.platform.lang, w, s) {
            return Some(Way::Through(s));
        }
        let is_late = w == Wave::QuadReadLane && args[1].as_value().is_some();
        (is_late && wants_known_lane(self.platform)).then_some(Way::ReadAll)
    }
}

impl Edit<Mono, Mono> for Rewrite<'_, '_> {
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
        let Some(way) = self.way(src, id) else {
            return false;
        };
        let i = &src.insts[id];
        let mut args = c.vals(src.args(id), self);
        let result = i.results.at(0);
        let to = src.values[result];
        let new = match way {
            Way::Through(s) => {
                let from = Facts::<Mono>::ty_of(self.t, &c.out, args[0]);
                let other = self.t.types.with_scalar(from, s);
                args[0] = reduce::val(self.t, &mut c.out, Op::Cast, 0, &[args[0]], other);
                // Whether all are equal is a truth value, whatever the threads compare.
                let given = if to == from { other } else { to };
                let v = c.out.val(Op::Wave, i.data, &args, given);
                reduce::val(self.t, &mut c.out, Op::Cast, 0, &[v], to)
            }
            Way::ReadAll => {
                let bool_ = Facts::<Mono>::bool_ty(self.t);
                let lane = Facts::<Mono>::ty_of(self.t, &c.out, args[1]);
                let s = self.t.types.get(lane).scalar().unwrap_or(Scalar::U32);
                let mut found = None;
                for k in 0..4 {
                    let k = Val::constant(self.t.consts.add(Const::Scalar(s, k)));
                    let one = c.out.val(Op::Wave, i.data, &[args[0], k], to);
                    found = Some(match found {
                        None => one,
                        Some(before) => {
                            let is = c.out.val(Op::Eq, 0, &[args[1], k], bool_);
                            c.out.val(Op::Select, 0, &[is, one, before], to)
                        }
                    });
                }
                found.expect("a quad has threads")
            }
        };
        c.map(result, new);
        true
    }
}
