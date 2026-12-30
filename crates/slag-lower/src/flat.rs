//! Which functions of the library lose the derivative of their arguments.

use slag_ir::{Op, Sym, TermId};
use slag_sema::{Level, Res, World};

/// Instructions that stand for operators, conversions and access to parts, not for functions.
pub fn is_plain(op: Op) -> bool {
    matches!(
        op,
        Op::Make
            | Op::Splat
            | Op::Field
            | Op::Elem
            | Op::WithField
            | Op::WithElem
            | Op::Swizzle
            | Op::WithSwizzle
            | Op::Cast
            | Op::Select
            | Op::Each
            | Op::Take
            | Op::Neg
            | Op::Add
            | Op::Sub
            | Op::Mul
            | Op::Div
            | Op::Rem
            | Op::CreateDyn
            | Op::Reinterpret
            | Op::NonUniform
    )
}

/// Whether no derivative goes through an instruction that stands for a function of the library.
///
/// `from` is the type of its first operand, and `to` that of its result.
pub fn is_flat(
    w: &mut World,
    func: Sym,
    op: Op,
    from: Option<TermId>,
    to: Option<TermId>,
) -> Res<bool> {
    if w.level(func)? != Level::None {
        return Ok(false);
    }
    let changes = match (from, to) {
        (Some(from), Some(to)) => !w.same_type(from, to),
        _ => true,
    };
    Ok(match op {
        // The constructors of a cooperative vector from one number or from numbers of another type are functions, unlike those of other vectors.
        Op::Splat | Op::Cast => changes && to.is_some_and(|t| w.as_coop_vec(t).is_some()),
        // A number read as its own type is the same number.
        Op::BitCast => changes,
        // `divide` is a function, although `/` is none.
        Op::Div => true,
        _ => !is_plain(op),
    })
}
