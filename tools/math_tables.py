"""Writes crates/slag-interp/src/math/tables.rs. Everything is computed with integers, so the output never depends on the machine."""

import os

P = 1700  # working precision in bits
ONE = 1 << P


def atan_inv(n):
    """atan(1/n)"""
    total, term, k = 0, ONE // n, 0
    while term:
        total += -term // (2 * k + 1) if k % 2 else term // (2 * k + 1)
        term //= n * n
        k += 1
    return total


def atan(num, den):
    """atan(num/den) for num <= den / 2"""
    total, term, k = 0, ONE * num // den, 0
    while term:
        total += -(term // (2 * k + 1)) if k % 2 else term // (2 * k + 1)
        term = term * num * num // (den * den)
        k += 1
    return total


def ln(num, den):
    """ln(num/den) by the series of atanh"""
    n, d = num - den, num + den
    total, term, k = 0, ONE * n // d, 0
    while abs(term) > 1:
        total += term // (2 * k + 1)
        term = term * n * n // (d * d)
        k += 1
    return 2 * total


def exp(x):
    """e^x for a fixed-point x"""
    total, term, k = 0, ONE, 0
    while abs(term) > 1:
        total += term
        k += 1
        term = term * x // (ONE * k)
    return total


def fixed(x, bits):
    """x rounded to a number with `bits` bits after the point"""
    return (x + (1 << (P - bits - 1))) >> (P - bits)


def big(x):
    """The exponent and the 128-bit mantissa of x"""
    e = x.bit_length() - 1 - P
    return e, fixed(x, 127 - e)


def table(name, doc, values, ty="u128", width=32):
    out = [f"/// {d}" for d in doc]
    out.append(f"pub const {name}: [{ty}; {len(values)}] = [")
    out += [f"    0x{v:0{width}x}," for v in values]
    return out + ["];"]


def constant(name, doc, x):
    e, m = big(x)
    return [f"/// {doc}", f"pub const {name}: Big = Big::new({e}, 0x{m:032x});"]


def factorial(n):
    return 1 if n < 2 else n * factorial(n - 1)


PI = 4 * (4 * atan_inv(5) - atan_inv(239))
LN2 = ln(2, 1)
LN10 = 3 * LN2 + ln(5, 4)

lines = [
    "//! Constants of [`super`], written by `tools/math_tables.py`.",
    "",
    "use super::big::Big;",
    "",
]
lines += constant("HALF_PI", "pi / 2", PI // 2)
lines += constant("PI", "pi", PI)
lines += constant("LN2", "ln 2", LN2)
lines += constant("LOG2_E", "log2 e", ONE * ONE // LN2)
lines += constant("LOG2_10", "log2 10", LN10 * ONE // LN2)
lines += constant("LOG10_2", "log10 2", LN2 * ONE // LN10)
lines += constant("DEGREES", "180 / pi", 180 * ONE * ONE // PI)
lines += constant("RADIANS", "pi / 180", PI // 180)
lines.append("")

two_over_pi = 2 * ONE * ONE // PI
limbs = [0] + [(two_over_pi >> (P - 64 * (i + 1))) & (2**64 - 1) for i in range(21)]
lines += table(
    "TWO_OVER_PI",
    ["2 / pi: 64 zero bits, then the bits after the binary point."],
    limbs,
    "u64",
    16,
)
lines += table(
    "EXP",
    ["1 / n!, with 127 bits after the point."],
    [fixed(ONE // factorial(n), 127) for n in range(17)],
)
lines += table(
    "SIN",
    ["1 / (2n + 1)!, with 127 bits after the point."],
    [fixed(ONE // factorial(2 * n + 1), 127) for n in range(18)],
)
lines += table(
    "COS",
    ["1 / (2n)!, with 127 bits after the point."],
    [fixed(ONE // factorial(2 * n), 127) for n in range(18)],
)
lines += table(
    "ODD",
    ["1 / (2n + 1), with 127 bits after the point."],
    [fixed(ONE // (2 * n + 1), 127) for n in range(12)],
)
lines += table(
    "INVERSE",
    ["1 / (n + 1), with 127 bits after the point."],
    [fixed(ONE // (n + 1), 127) for n in range(21)],
)
lines += table(
    "EXP2",
    ["2^(n / 32), with 127 bits after the point."],
    [fixed(exp(LN2 * n // 32), 127) for n in range(32)],
)
lines += table(
    "ATAN",
    ["atan(n / 32), with 128 bits after the point."],
    [fixed(atan(n, 32) if n <= 16 else PI // 4 - atan(32 - n, 32 + n), 128) for n in range(33)],
)
centers = [512] + [round(512 * 128 / (128 + 2 * i + 1)) for i in range(1, 63)] + [256]
lines += table(
    "LOG_CENTER",
    ["512 / c for the center c of the n-th of 64 parts of the numbers from 1 to 2.", "The first and the last are exact, so that logarithms near zero stay precise."],
    centers,
    "u16",
    3,
)
lines += table(
    "LOG_VALUE",
    ["log2(512 / n) for each n of [`LOG_CENTER`], with 127 bits after the point."],
    [fixed(ln(512, c) * ONE // LN2, 127) for c in centers],
)

path = os.path.join(os.path.dirname(__file__), "../crates/slag-interp/src/math/tables.rs")
with open(path, "w") as f:
    f.write("\n".join(lines) + "\n")
