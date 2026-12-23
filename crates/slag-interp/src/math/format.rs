//! How the three float types of the language are stored.

use super::big::Big;

/// A binary float type of IEEE 754.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Format {
    /// Significant bits, with the one that is not stored.
    digits: u32,
    exp_bits: u32,
}

pub const F16: Format = Format {
    digits: 11,
    exp_bits: 5,
};
pub const F32: Format = Format {
    digits: 24,
    exp_bits: 8,
};
pub const F64: Format = Format {
    digits: 53,
    exp_bits: 11,
};

/// What a pattern of bits means.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Real {
    Nan,
    /// The flag says that it is negative.
    Inf(bool),
    Finite(Big),
}

impl Format {
    /// A format with so many significant bits, counting the one that is not stored, and so many bits of exponent.
    pub const fn new(digits: u32, exp_bits: u32) -> Format {
        Format { digits, exp_bits }
    }
    fn exp_mask(self) -> u64 {
        (1 << self.exp_bits) - 1
    }
    /// The exponent of the smallest normal number.
    fn min_exp(self) -> i32 {
        2 - (1 << (self.exp_bits - 1))
    }
    fn sign(self, neg: bool) -> u64 {
        (neg as u64) << (self.digits + self.exp_bits - 1)
    }
    pub fn inf(self, neg: bool) -> u64 {
        self.sign(neg) | self.exp_mask() << (self.digits - 1)
    }
    /// The only NaN that calculations give. Machines differ in the bits of theirs.
    pub fn nan(self) -> u64 {
        self.inf(false) | 1 << (self.digits - 2)
    }
    pub fn zero(self, neg: bool) -> u64 {
        self.sign(neg)
    }
    pub fn one(self) -> u64 {
        (self.exp_mask() >> 1) << (self.digits - 1)
    }
    pub fn read(self, bits: u64) -> Real {
        let neg = bits & self.sign(true) != 0;
        let exp = bits >> (self.digits - 1) & self.exp_mask();
        let man = bits & ((1 << (self.digits - 1)) - 1);
        let last = self.min_exp() - (self.digits as i32 - 1);
        match exp {
            0 => Real::Finite(Big::scaled(neg, man as u128, last)),
            e if e == self.exp_mask() && man == 0 => Real::Inf(neg),
            e if e == self.exp_mask() => Real::Nan,
            e => {
                let man = man | 1 << (self.digits - 1);
                Real::Finite(Big::scaled(neg, man as u128, last + e as i32 - 1))
            }
        }
    }
    /// The nearest number of the format. Of two that are equally near it is the one that ends in zero.
    pub fn round(self, x: Big) -> u64 {
        let sign = self.sign(x.neg);
        let (min, max) = (self.min_exp(), 1 - self.min_exp());
        if x.is_zero() || x.exp < min - self.digits as i32 {
            return sign;
        }
        if x.exp > max {
            return self.inf(x.neg);
        }
        // Below the normal numbers, every step down leaves one digit less.
        let digits = self.digits as i32 - (min - x.exp).max(0);
        let shift = (128 - digits) as u32;
        let kept = x.man.checked_shr(shift).unwrap_or(0) as u64;
        let rest = x.man - (kept as u128).checked_shl(shift).unwrap_or(0);
        let half = 1u128 << (shift - 1);
        let up = rest > half || (rest == half && kept & 1 == 1);
        let base = match x.exp >= min {
            true => ((x.exp - min) as u64) << (self.digits - 1),
            false => 0,
        };
        // A carry moves into the exponent, and from the largest number to infinity, as it should.
        sign | (base + kept + up as u64)
    }
}
