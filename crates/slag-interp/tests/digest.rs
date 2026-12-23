//! One number for a great many results, so that a machine that computes anything differently is noticed.

use slag_base::digest::Hasher;
use slag_interp::scalar;
use slag_ir::{Op, Scalar};

/// Values of all sizes, with the special ones of each type among them.
fn inputs(s: Scalar) -> Vec<u64> {
    let top = 1u64 << (s.bits() - 1);
    let mut all = vec![0, 1, 2, 3, top, top - 1, top | 1, u64::MAX];
    for x in [
        1.0,
        -1.0,
        0.5,
        -2.5,
        100.25,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
        1e-300,
        1e300,
    ] {
        all.push(if s.is_float() {
            scalar::from_f64(s, x)
        } else {
            x as i64 as u64
        });
    }
    let mut state = 88172645463325252u64;
    for k in 0..150 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        all.push(match s.is_float() && k % 3 > 0 {
            true => scalar::from_f64(s, (state >> 20) as f64 / 2f64.powi(38 + k % 11) - 32.0),
            false => state >> (state % s.bits() as u64),
        });
    }
    all.into_iter().map(|v| s.wrap(v)).collect()
}

#[test]
fn all_machines_compute_the_same_bits() {
    let mut h = Hasher::new();
    let mut count = 0u32;
    let mut add = |v: u64| {
        h.update(&v.to_le_bytes());
        count += 1;
    };
    for s in Scalar::ALL {
        let x = inputs(s);
        let other = |i: usize, by: usize| x[(i * by + by) % x.len()];
        for &op in Op::ALL {
            for f in [scalar::unary(op, s), scalar::bit_count(op, s)]
                .into_iter()
                .flatten()
            {
                x.iter().for_each(|&a| add(f(s, a)));
            }
            if let Some(f) = scalar::binary(op, s) {
                for (i, &a) in x.iter().enumerate() {
                    add(f(s, a, other(i, 7)));
                    add(f(s, a, other(i, 31)));
                }
            }
            if let Some(f) = scalar::ternary(op, s) {
                for (i, &a) in x.iter().enumerate() {
                    add(f(s, a, other(i, 11), other(i, 29)));
                }
            }
            if let Some(f) = scalar::pair(op, s) {
                for (i, &a) in x.iter().enumerate() {
                    let (low, high) = f(s, a, other(i, 13));
                    add(low);
                    add(high);
                }
            }
        }
        for to in Scalar::ALL {
            x.iter().for_each(|&a| add(scalar::cast(s, to, a)));
        }
    }
    assert!(count > 100_000, "{count}");
    assert_eq!(
        h.finish().to_string(),
        "429042e2817cc32946b110f784dfd300e79bd34f129075334c8a005228dd79b9"
    );
}
