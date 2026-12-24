//! Values of the cases of an enum that do not give one themselves.

use crate::world::*;
use slag_base::{Diag, text};
use slag_ir::{Scalar, Sym, TermId};

/// The value after another one, and whether counting starts again with it.
///
/// Each case of `[Flags]` is the next bit, and each other case the next number.
fn next(tag: Scalar, value: i64, is_flags: bool) -> (u64, bool) {
    let bits = if tag == Scalar::Bool { 1 } else { tag.bits() };
    let mask = u64::MAX >> (64 - bits);
    let value = value as u64 & mask;
    if is_flags {
        return match value.wrapping_shl(1) & mask {
            _ if value == 0 => (1, false),
            0 => (1, true),
            n => (tag.wrap(n), false),
        };
    }
    let largest = match tag.is_signed() {
        true => mask >> 1,
        false => mask,
    };
    (tag.wrap(value.wrapping_add(1) & mask), value == largest)
}

impl World {
    /// The value of a case that has none in the source. `None` when the one before it has none either.
    pub(crate) fn implicit_case(&mut self, s: Sym, tag: TermId) -> Res<Option<u64>> {
        let data = self.syms[s];
        let is_flags = self.is_flags(data.parent);
        let Some(earlier) = data.index.checked_sub(1) else {
            return Ok(Some(is_flags as u64));
        };
        // A case never stands before its own number, so the search does not grow with the enum.
        let mut all = self.children_of(data.parent).iter().skip(earlier as usize);
        let is_before = |&&c: &&Sym| self.kind(c) == Kind::Case && self.syms[c].index == earlier;
        let Some(&before) = all.find(is_before) else {
            return Ok(None);
        };
        let known = self.value_of(before)?.and_then(|v| self.terms.as_int(v));
        let (Some(value), Some(tag)) = (known, tag.as_scalar()) else {
            return Ok(None);
        };
        let (bits, starts_again) = next(tag, value, is_flags);
        if starts_again {
            let (name, last) = (self.sym_name(s), self.sym_name(before));
            let n = match tag.is_signed() {
                true => text!("{}", bits as i64),
                false => text!("{bits}"),
            };
            let tag = tag.name();
            let what = match is_flags {
                true => {
                    text!("'{last}' is the last bit of '{tag}', so '{name}' starts again with {n}")
                }
                false => {
                    text!("'{last}' is the largest '{tag}', so '{name}' starts again with {n}")
                }
            };
            let help = text!("write a value for '{name}', or give the enum a type with more bits");
            self.diags
                .push(Diag::warning(32006, data.span, what).help(help));
        }
        Ok(Some(bits))
    }
}
