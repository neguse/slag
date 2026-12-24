use core::fmt;
use core::ops::{Add, AddAssign, Mul};

/// An amount of bytes or of binding numbers.
///
/// Two amounts are not numbers. An array whose length only the host knows is [`Size::UNBOUNDED`].
/// Something too large to count is [`Size::UNKNOWN`], so that a sum that overflows never looks like a small one.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Size(u64);

impl Size {
    pub const ZERO: Size = Size(0);
    pub const ONE: Size = Size(1);
    pub const UNKNOWN: Size = Size(u64::MAX - 1);
    pub const UNBOUNDED: Size = Size(u64::MAX);
    pub const fn new(n: u64) -> Size {
        Size(if n < Size::UNKNOWN.0 {
            n
        } else {
            Size::UNKNOWN.0
        })
    }
    pub fn is_zero(self) -> bool {
        self.0 == 0
    }
    pub fn finite(self) -> Option<u64> {
        (self < Size::UNKNOWN).then_some(self.0)
    }
    /// The amount as a number that fits the IR. `None` also for sizes of 4 GiB and more.
    pub fn small(self) -> Option<u32> {
        self.finite().and_then(|n| u32::try_from(n).ok())
    }
    /// The amount with another one added or taken away. `None` when nothing is left to take away.
    pub fn moved(self, by: i32) -> Option<Size> {
        match self.finite() {
            Some(n) => n.checked_add_signed(by.into()).map(Size::new),
            None => Some(self),
        }
    }
    /// The next multiple of `align`, which is a power of two.
    pub fn round_up(self, align: u64) -> Size {
        match self.finite() {
            Some(n) => match n.checked_add(align - 1) {
                Some(n) => Size::new(n & !(align - 1)),
                None => Size::UNKNOWN,
            },
            None => self,
        }
    }
    fn combine(self, other: Size, f: impl Fn(u64, u64) -> Option<u64>) -> Size {
        match (self.finite(), other.finite()) {
            (Some(a), Some(b)) => f(a, b).map_or(Size::UNKNOWN, Size::new),
            _ if self == Size::UNKNOWN || other == Size::UNKNOWN => Size::UNKNOWN,
            _ => Size::UNBOUNDED,
        }
    }
}

impl From<u32> for Size {
    fn from(n: u32) -> Size {
        Size(n as u64)
    }
}

impl Add for Size {
    type Output = Size;
    fn add(self, other: Size) -> Size {
        self.combine(other, u64::checked_add)
    }
}

impl AddAssign for Size {
    fn add_assign(&mut self, other: Size) {
        *self = *self + other;
    }
}

impl Mul for Size {
    type Output = Size;
    /// Nothing, however often it is repeated, is nothing.
    fn mul(self, other: Size) -> Size {
        let zero = self.is_zero() || other.is_zero();
        if zero && self != Size::UNKNOWN && other != Size::UNKNOWN {
            return Size::ZERO;
        }
        self.combine(other, u64::checked_mul)
    }
}

impl fmt::Display for Size {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Size::UNBOUNDED => f.write_str("unbounded"),
            Size::UNKNOWN => f.write_str("unknown"),
            Size(n) => n.fmt(f),
        }
    }
}

impl fmt::Debug for Size {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_that_are_not_numbers_stay_visible() {
        let (n, all, lost) = (Size::new(12), Size::UNBOUNDED, Size::UNKNOWN);
        assert_eq!(n + all, all);
        assert_eq!(all + lost, lost);
        assert_eq!(Size::ZERO * all, Size::ZERO);
        assert_eq!(Size::ZERO * lost, lost);
        assert_eq!(Size::new(1 << 40) * Size::new(1 << 40), lost);
        assert_eq!(Size::new(u64::MAX - 2) + Size::ONE, lost);
        assert_eq!(n.round_up(16), Size::new(16));
        assert_eq!(all.round_up(16), all);
        assert_eq!(Size::new(1 << 32).small(), None);
    }
}
