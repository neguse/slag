//! 16-bit floats, which stable Rust has no type for.

/// Rounds to the nearest 16-bit float, ties to even. Works from `f64` so that a value is rounded once.
pub fn to_f16_bits(x: f64) -> u16 {
    let bits = x.to_bits();
    let sign = ((bits >> 48) & 0x8000) as u16;
    let exp = ((bits >> 52) & 0x7ff) as i32;
    let man = bits & 0x000f_ffff_ffff_ffff;
    if exp == 0x7ff {
        // Keep NaN a NaN even when its payload does not fit.
        return sign | 0x7c00 | if man != 0 { 0x200 } else { 0 };
    }
    let e = exp - 1023;
    if e > 15 {
        return sign | 0x7c00;
    }
    if e < -25 {
        return sign;
    }
    let full = man | (1u64 << 52);
    // Normal results keep 10 fraction bits. Smaller ones lose a bit for every step below 2^-14.
    let shift = if e >= -14 { 42 } else { 42 + (-14 - e) };
    let kept = full >> shift;
    let rest = full & ((1u64 << shift) - 1);
    let half = 1u64 << (shift - 1);
    let up = rest > half || (rest == half && kept & 1 == 1);
    let kept = kept + up as u64;
    let base = if e >= -14 { ((e + 14) as u64) << 10 } else { 0 };
    // A carry out of the fraction moves into the exponent, which is the right result.
    sign | (base + kept) as u16
}

pub fn from_f16_bits(h: u16) -> f32 {
    let sign = ((h & 0x8000) as u32) << 16;
    let exp = ((h >> 10) & 0x1f) as u32;
    let man = (h & 0x3ff) as u32;
    f32::from_bits(match (exp, man) {
        (0, 0) => sign,
        (0, _) => {
            let shift = man.leading_zeros() - 21;
            sign | ((113 - shift) << 23) | (((man << shift) & 0x3ff) << 13)
        }
        (31, 0) => sign | 0x7f80_0000,
        (31, _) => sign | 0x7fc0_0000 | (man << 13),
        _ => sign | ((exp + 112) << 23) | (man << 13),
    })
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
    fn rounds_to_even_and_overflows_to_infinity() {
        assert_eq!(to_f16_bits(65519.0), 0x7bff);
        assert_eq!(to_f16_bits(65520.0), 0x7c00);
        assert_eq!(to_f16_bits(1.0 + 1.0 / 2048.0), 0x3c00);
        assert_eq!(to_f16_bits(1.0 + 3.0 / 2048.0), 0x3c02);
        assert_eq!(to_f16_bits(2f64.powi(-25)), 0);
        assert_eq!(to_f16_bits(1.5 * 2f64.powi(-25)), 1);
    }
}
