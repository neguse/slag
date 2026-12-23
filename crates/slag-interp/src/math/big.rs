//! Real numbers with 128 significant bits, made of integers.
//!
//! No operation here rounds to nearest. Each is off by a few units of the last place, which is far below what a result in 64 bits shows.

/// `man * 2^(exp - 127)`, where the top bit of `man` is set. Zero has a `man` of zero and keeps its sign.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Big {
    pub neg: bool,
    pub exp: i32,
    pub man: u128,
}

pub const ONE: Big = Big::new(0, 1 << 127);

const LOW: u128 = u64::MAX as u128;

/// The upper half of a product.
#[inline]
pub fn mul_high(a: u128, b: u128) -> u128 {
    let (a1, a0) = (a >> 64, a & LOW);
    let (b1, b0) = (b >> 64, b & LOW);
    let low = (a0 * b0) >> 64;
    let (m, n) = (a1 * b0, a0 * b1);
    let middle = low + (m & LOW) + (n & LOW);
    a1 * b1 + (m >> 64) + (n >> 64) + (middle >> 64)
}

impl Big {
    pub const fn new(exp: i32, man: u128) -> Big {
        Big {
            neg: false,
            exp,
            man,
        }
    }
    /// `n * 2^exp`
    pub fn scaled(neg: bool, n: u128, exp: i32) -> Big {
        let shift = n.leading_zeros();
        if n == 0 {
            return Big {
                neg,
                exp: 0,
                man: 0,
            };
        }
        Big {
            neg,
            exp: exp + 127 - shift as i32,
            man: n << shift,
        }
    }
    pub fn int(n: i32) -> Big {
        Big::scaled(n < 0, n.unsigned_abs() as u128, 0)
    }
    pub fn is_zero(self) -> bool {
        self.man == 0
    }
    pub fn abs(self) -> Big {
        Big { neg: false, ..self }
    }
    pub fn negate(self) -> Big {
        Big {
            neg: !self.neg,
            ..self
        }
    }
    /// Negates when asked to.
    pub fn flip(self, neg: bool) -> Big {
        Big {
            neg: self.neg != neg,
            ..self
        }
    }
    /// `self * 2^n`
    pub fn shift(self, n: i32) -> Big {
        Big {
            exp: self.exp + n,
            ..self
        }
    }
    /// Whether the absolute value is smaller than that of the other number.
    pub fn is_below(self, b: Big) -> bool {
        if self.is_zero() || b.is_zero() {
            return !b.is_zero();
        }
        (self.exp, self.man) < (b.exp, b.man)
    }
    pub fn mul(self, b: Big) -> Big {
        let neg = self.neg != b.neg;
        if self.is_zero() || b.is_zero() {
            return Big {
                neg,
                exp: 0,
                man: 0,
            };
        }
        let man = mul_high(self.man, b.man);
        let short = man >> 127 == 0;
        Big {
            neg,
            exp: self.exp + b.exp + !short as i32,
            man: man << short as u32,
        }
    }
    pub fn add(self, b: Big) -> Big {
        let (a, b) = if self.is_below(b) {
            (b, self)
        } else {
            (self, b)
        };
        if b.is_zero() {
            return if a.is_zero() {
                Big {
                    neg: a.neg && b.neg,
                    ..a
                }
            } else {
                a
            };
        }
        let small = b.man.checked_shr((a.exp - b.exp) as u32).unwrap_or(0);
        if a.neg == b.neg {
            let (sum, carry) = a.man.overflowing_add(small);
            return Big {
                neg: a.neg,
                exp: a.exp + carry as i32,
                man: sum >> carry as u32 | (carry as u128) << 127,
            };
        }
        match a.man - small {
            0 => Big::new(0, 0),
            rest => Big::scaled(a.neg, rest, a.exp - 127),
        }
    }
    pub fn sub(self, b: Big) -> Big {
        self.add(b.negate())
    }
    /// The divisor must not be zero.
    pub fn div(self, b: Big) -> Big {
        let neg = self.neg != b.neg;
        if b.man == 1 << 127 {
            return self.shift(-b.exp).flip(b.neg);
        }
        // Newton's iteration doubles the correct bits, from the 52 of a 64-bit division to more than 128 in two steps.
        const SCALE: f64 = (1u128 << 127) as f64;
        const UNIT: u128 = 1 << 127;
        let mut r = ((SCALE / (b.man >> 64) as f64) as u64 as u128) << 64;
        for _ in 0..2 {
            let p = mul_high(b.man, r);
            r = if p <= UNIT {
                r.saturating_add(mul_high(r, UNIT - p) << 1)
            } else {
                r - (mul_high(r, p - UNIT) << 1)
            };
        }
        // `r` is the inverse of the mantissa with 128 bits after the point, so it is one place lower than a mantissa.
        let shift = r.leading_zeros();
        let inverse = Big {
            neg: false,
            exp: -1 - shift as i32 - b.exp,
            man: r << shift,
        };
        Big {
            neg,
            ..self.mul(inverse)
        }
    }
    /// The number must not be negative.
    pub fn sqrt(self) -> Big {
        if self.is_zero() {
            return self;
        }
        let high = if self.exp & 1 == 0 {
            self.man >> 1
        } else {
            self.man
        };
        let root = high.isqrt();
        let rest = high - root * root;
        // The next 64 bits of the root, by one step of Newton's iteration.
        let next = ((rest << 62) / root) << 1;
        Big {
            neg: false,
            exp: self.exp >> 1,
            man: (root << 64).saturating_add(next),
        }
    }
    /// The absolute value with `whole` bits before the point and the rest after it. It has to be below `2^whole`.
    pub fn fixed(self, whole: i32) -> u128 {
        self.man
            .checked_shr((whole - 1 - self.exp) as u32)
            .unwrap_or(0)
    }
    /// The square with 128 bits after the point, of a number below one.
    pub fn square_fixed(self) -> u128 {
        mul_high(self.man, self.man)
            .checked_shr((-2 - 2 * self.exp) as u32)
            .unwrap_or(0)
    }
    /// The absolute value if it is an integer below 2^16.
    pub fn small_int(self) -> Option<u32> {
        (self.parity().0 && self.exp < 16).then(|| self.fixed(128) as u32)
    }
    /// Whether the number is an integer, and whether it is an odd one.
    pub fn parity(self) -> (bool, bool) {
        if self.is_zero() || self.exp >= 128 {
            return (true, false);
        }
        if self.exp < 0 {
            return (false, false);
        }
        let shift = 127 - self.exp as u32;
        let whole = self.man.trailing_zeros() >= shift;
        (whole, whole && self.man >> shift & 1 == 1)
    }
}
