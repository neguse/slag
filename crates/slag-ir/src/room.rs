//! How large a program may become while passes change it and emitters write it.

use crate::{Expanded, Module};
use slag_base::{Diag, Diags};

/// What a pass needs for an instruction. It holds the old and the new body of a function at the same time, and lists that grow.
const BYTES: u64 = 256;
/// What an emitter knows about the value of an instruction until the end of the function.
const BYTES_OF_VALUE: u64 = 256;
/// How often the code of a program is there at the same time: while a list grows, and when the parts are put together.
const COPIES: u64 = 3;

/// The memory that is left for a program while it is made fit for a target.
///
/// A few lines can stand for millions of instructions: functions that call another one twice, structs that contain another one twice, or loops that are written out.
/// So whoever makes code asks here how much of it there may be.
#[derive(Clone, Debug)]
pub struct Room {
    bytes: u64,
    is_over: bool,
}

impl Room {
    /// The instructions that a program may have in any step, however much memory there is. Real programs have a hundredth of them.
    pub const MOST: usize = 1 << 22;

    pub fn new(bytes: u64) -> Room {
        Room {
            bytes,
            is_over: false,
        }
    }
    /// For whoever has no limit, such as a test.
    pub fn unlimited() -> Room {
        Room::new(u64::MAX)
    }
    /// How many instructions fit, when there may be `most` with any amount of memory.
    pub fn insts(&self, most: usize) -> usize {
        let fitting = usize::try_from(self.bytes / BYTES).unwrap_or(usize::MAX);
        fitting.min(most)
    }
    /// Refuses a program that would get more than [`Room::insts`] says.
    ///
    /// The diagnostic is for one that is too large whatever the host allows.
    /// Otherwise the program is not to blame, and the host hears that its limit has been reached.
    pub fn refuse(&mut self, most: usize, diags: &mut Diags, why: Diag) {
        match self.insts(most) < most {
            true => self.is_over = true,
            false => diags.push(why),
        }
    }
    /// Whether there is room to work on a program as it is.
    pub fn takes<P: Expanded>(&mut self, m: &Module<P>) -> bool {
        self.fits(m.insts() as u64 * BYTES)
    }
    /// How many bytes the code of a program may have, whether it is text or not.
    pub fn code<P: Expanded>(&self, m: &Module<P>) -> usize {
        let values = m.insts() as u64 * BYTES_OF_VALUE;
        let left = self.bytes.saturating_sub(values) / COPIES;
        usize::try_from(left).unwrap_or(usize::MAX)
    }
    /// Says that something would have become larger than it may.
    pub fn overflow(&mut self) {
        self.is_over = true;
    }
    /// Counts something that stays, such as the code for the first of several entry points. Says whether it fits.
    pub fn keep(&mut self, bytes: usize) -> bool {
        let fits = self.fits(bytes as u64);
        self.bytes = self.bytes.saturating_sub(bytes as u64);
        fits
    }
    fn fits(&mut self, bytes: u64) -> bool {
        self.is_over |= bytes > self.bytes;
        !self.is_over
    }
    /// Whether something was refused because the host allows no more memory. Then no diagnostic says so, and what was made is of no use.
    pub fn is_over(&self) -> bool {
        self.is_over
    }
}
