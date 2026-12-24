//! Floats that stable Rust has no type for.

/// How the bits of a small float are divided. The sign is the highest bit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Small {
    exponent: u32,
    fraction: u32,
    /// Whether the highest exponent is for infinity and NaN. Otherwise only the highest number of all is NaN, and nothing is infinite.
    has_infinity: bool,
}

pub const F16: Small = Small::new(5, 10, true);
pub const BFLOAT16: Small = Small::new(8, 7, true);
pub const E5M2: Small = Small::new(5, 2, true);
pub const E4M3: Small = Small::new(4, 3, false);

impl Small {
    const fn new(exponent: u32, fraction: u32, has_infinity: bool) -> Small {
        Small {
            exponent,
            fraction,
            has_infinity,
        }
    }
    const fn bias(self) -> i32 {
        (1 << (self.exponent - 1)) - 1
    }
    const fn highest(self) -> u32 {
        (1 << (self.exponent + self.fraction)) - 1
    }
    const fn infinity(self) -> u32 {
        ((1 << self.exponent) - 1) << self.fraction
    }
    /// Rounds to the nearest number, ties to even. Works from `f64` so that a value is rounded once.
    ///
    /// Without infinity, what is larger than the largest number becomes NaN.
    pub fn bits_of(self, x: f64) -> u32 {
        let bits = x.to_bits();
        let sign = ((bits >> 63) as u32) << (self.exponent + self.fraction);
        let man = bits & 0x000f_ffff_ffff_ffff;
        if x.is_nan() {
            // Keep NaN a NaN even when its payload does not fit.
            let quiet = 1 << (self.fraction - 1);
            return sign
                | match self.has_infinity {
                    true => self.infinity() | quiet,
                    false => self.highest(),
                };
        }
        let largest = self.value_of(self.highest() - 1);
        if !self.has_infinity && x.abs() > largest {
            return sign | self.highest();
        }
        let e = ((bits >> 52) & 0x7ff) as i32 - 1023;
        let least = 1 - self.bias();
        if e > self.bias() && self.has_infinity {
            return sign | self.infinity();
        }
        if e < least - self.fraction as i32 - 1 {
            return sign;
        }
        let full = man | (1u64 << 52);
        // Normal results keep all fraction bits. Smaller ones lose a bit for every step below the least normal number.
        let shift = 52 - self.fraction as i32 + (least - e).max(0);
        let kept = full >> shift;
        let rest = full & ((1u64 << shift) - 1);
        let half = 1u64 << (shift - 1);
        let up = rest > half || (rest == half && kept & 1 == 1);
        let kept = kept as u32 + up as u32;
        let base = ((e - least).max(0) as u32) << self.fraction;
        // A carry out of the fraction moves into the exponent, which is the right result.
        sign | (base + kept)
    }
    /// The number that the bits stand for, which is exact.
    pub fn value_of(self, bits: u32) -> f64 {
        let exp = (bits & self.infinity()) >> self.fraction;
        let man = bits & ((1 << self.fraction) - 1);
        let abs = bits & self.highest();
        let size = if self.has_infinity && abs >= self.infinity() {
            match man {
                0 => f64::INFINITY,
                _ => f64::NAN,
            }
        } else if !self.has_infinity && abs == self.highest() {
            f64::NAN
        } else {
            let (hidden, exp) = match exp {
                0 => (0, 1),
                _ => (1 << self.fraction, exp),
            };
            // A power of two that a `f64` always has as a normal number.
            let power = exp as i64 - self.bias() as i64 - self.fraction as i64 + 1023;
            (hidden | man) as f64 * f64::from_bits((power as u64) << 52)
        };
        match bits > self.highest() {
            true => -size,
            false => size,
        }
    }
}

pub fn to_f16_bits(x: f64) -> u16 {
    F16.bits_of(x) as u16
}

/// The same for the bits of a `f32`. NaN keeps the highest bits of what it carries, and stays NaN when only lower ones are set.
pub fn f16_of_f32_bits(bits: u32) -> u16 {
    let x = f32::from_bits(bits);
    if !x.is_nan() {
        return to_f16_bits(x as f64);
    }
    let carried = (bits & 0x007f_ffff) >> 13;
    (bits >> 16 & 0x8000 | F16.infinity() | carried.max(1)) as u16
}

pub fn from_f16_bits(h: u16) -> f32 {
    F16.value_of(h as u32) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_f16_survives_a_round_trip() {
        for h in 0..=u16::MAX {
            let f = from_f16_bits(h);
            if f.is_nan() {
                assert!(from_f16_bits(to_f16_bits(f as f64)).is_nan());
            } else {
                assert_eq!(to_f16_bits(f as f64), h);
            }
        }
    }

    #[test]
    fn nan_keeps_what_fits_of_its_payload() {
        let half = |bits: u32| f16_of_f32_bits(bits);
        assert_eq!(half(0x7f80_0001), 0x7c01);
        assert_eq!(half(0xffa0_0000), 0xfd00);
        assert_eq!(half(0x7fff_ffff), 0x7fff);
        assert_eq!(half(0x7f80_0000), 0x7c00);
        assert_eq!(half(0x3fc0_0000), 0x3e00);
    }

    #[test]
    fn rounds_to_even_and_overflows_to_infinity() {
        assert_eq!(to_f16_bits(65519.0), 0x7bff);
        assert_eq!(to_f16_bits(65520.0), 0x7c00);
        assert_eq!(to_f16_bits(1.0 + 1.0 / 2048.0), 0x3c00);
        assert_eq!(to_f16_bits(1.0 + 3.0 / 2048.0), 0x3c02);
        assert_eq!(to_f16_bits(2f64.powi(-25)), 0);
        assert_eq!(to_f16_bits(1.5 * 2f64.powi(-25)), 1);
    }

    #[test]
    fn every_small_float_survives_a_round_trip() {
        for (kind, bits) in [(F16, 16), (BFLOAT16, 16), (E5M2, 8), (E4M3, 8)] {
            for b in 0..1u32 << bits {
                let x = kind.value_of(b);
                match x.is_nan() {
                    true => assert!(kind.value_of(kind.bits_of(x)).is_nan()),
                    false => assert_eq!(kind.bits_of(x), b, "{kind:?} {x}"),
                }
            }
        }
    }

    #[test]
    fn small_floats_have_the_values_of_their_formats() {
        for (x, e4m3, e5m2, b16) in [
            (1.0, 0x38, 0x3c, 0x3f80),
            (-2.0, 0xc0, 0xc0, 0xc000),
            (1.25, 0x3a, 0x3d, 0x3fa0),
            (448.0, 0x7e, 0x5f, 0x43e0),
            (450.0, 0x7f, 0x5f, 0x43e1),
            (1e30, 0x7f, 0x7c, 0x714a),
            // Halfway between the largest number below the least normal one, and that one.
            (15.0 / 1024.0, 0x08, 0x24, 0x3c70),
            // Half of the least number is a tie, and zero is even.
            (1.0 / 1024.0, 0x00, 0x14, 0x3a80),
        ] {
            assert_eq!(E4M3.bits_of(x), e4m3, "{x}");
            assert_eq!(E5M2.bits_of(x), e5m2, "{x}");
            assert_eq!(BFLOAT16.bits_of(x), b16, "{x}");
        }
        assert_eq!(E5M2.bits_of(f64::NEG_INFINITY), 0xfc);
        assert_eq!(E4M3.bits_of(f64::NEG_INFINITY), 0xff);
    }
}
