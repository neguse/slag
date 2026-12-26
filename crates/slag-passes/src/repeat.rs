//! Loops that passes write to move long arrays.

use crate::facts::{Facts, Tables};
use slag_ir::*;

/// The longest array whose elements are moved one by one. A longer one gets a loop, so that the code does not grow with it.
pub const UNROLLED: u32 = 16;

/// A loop that is being written. What is appended until [`Repeat::close`] runs in each round.
pub struct Repeat {
    inst: InstId,
    /// The number of the round, from 0 on.
    pub round: Val,
}

impl Repeat {
    /// Opens a loop with this number of rounds, which has to be a `uint`.
    pub fn open(t: &mut Tables, out: &mut Builder<Mono>, rounds: Val) -> Repeat {
        let uint = Facts::<Mono>::uint_ty(t);
        let bool_ = Facts::<Mono>::bool_ty(t);
        let zero = Facts::<Mono>::uint(t, 0);
        let inst = out.begin(Op::Loop, 0, &[zero], 2, &[]);
        let round = Val::value(out.open(inst, 0, &[uint]).at(0));
        let more = out.val(Op::Lt, 0, &[round, rounds], bool_);
        let test = out.begin(Op::If, 0, &[more], 2, &[]);
        out.open(test, 0, &[]);
        out.jump(Op::Break, test, &[]);
        out.close();
        out.open(test, 1, &[]);
        out.jump(Op::Break, inst, &[]);
        out.close();
        Repeat { inst, round }
    }
    pub fn close(self, t: &mut Tables, out: &mut Builder<Mono>) {
        let uint = Facts::<Mono>::uint_ty(t);
        let one = Facts::<Mono>::uint(t, 1);
        out.jump(Op::Continue, self.inst, &[]);
        out.close();
        out.open(self.inst, 1, &[]);
        let next = out.val(Op::Add, 0, &[self.round, one], uint);
        out.jump(Op::Next, self.inst, &[next]);
        out.close();
    }
}
