#!/usr/bin/env python3
"""Writes correctly rounded results of the elementary functions, for the tests of slag-interp.

    python3 tools/math_reference.py 24 1 > crates/slag-interp/tests/math.txt

The arguments are the number of values for each function and format, and the seed of the random ones.
A line holds the function, the format, the operands and the result, all as the bits of the format in hexadecimal.

The results come from decimal arithmetic with 80 digits and from fractions, and nothing here is shared with the code that is tested.
Where a result can lie exactly between two numbers of the format, it is computed as a fraction, so that ties are ties.
"""

import random
import sys
from decimal import MAX_EMAX, MIN_EMIN, Decimal, getcontext, localcontext
from fractions import Fraction

getcontext().prec = 80
getcontext().Emax = MAX_EMAX
getcontext().Emin = MIN_EMIN

# Significant bits, counting the hidden one, and bits of the exponent.
FORMATS = {"f64": (53, 11), "f32": (24, 8), "f16": (11, 5)}

# Values that are not numbers are these strings.
NAN, INF, NEG_INF = "nan", "inf", "-inf"


def compute_pi(digits):
    with localcontext() as context:
        context.prec = digits + 10

        def inverse_atan(n):
            term = total = Decimal(1) / n
            k = 1
            while True:
                term = -term / (n * n)
                k += 2
                following = total + term / k
                if following == total:
                    return total
                total = following

        return 4 * (4 * inverse_atan(5) - inverse_atan(239))


PI = compute_pi(80)
# Reducing the largest double needs as many digits as it has.
LONG_PI = compute_pi(420)
LN2 = Decimal(2).ln()
LN10 = Decimal(10).ln()


def decode(bits, fmt):
    """The value of a number of a format as a fraction or one of the strings, and its sign."""
    digits, exp_bits = FORMATS[fmt]
    mantissa = bits & ((1 << (digits - 1)) - 1)
    exp = bits >> (digits - 1) & ((1 << exp_bits) - 1)
    negative = bool(bits >> (digits + exp_bits - 1) & 1)
    lowest = 2 - (1 << (exp_bits - 1))
    if exp == (1 << exp_bits) - 1:
        return (NAN if mantissa else NEG_INF if negative else INF), negative
    if exp == 0:
        value = Fraction(mantissa) * Fraction(2) ** (lowest - digits + 1)
    else:
        value = Fraction(mantissa + (1 << (digits - 1))) * Fraction(2) ** (exp - 1 + lowest - digits + 1)
    return (-value if negative else value), negative


def encode(value, fmt, negative_zero=False):
    """The nearest number of a format, with ties to even."""
    digits, exp_bits = FORMATS[fmt]
    sign = 1 << (digits + exp_bits - 1)
    infinity = ((1 << exp_bits) - 1) << (digits - 1)
    if isinstance(value, str):
        return {NAN: infinity | 1 << (digits - 2), INF: infinity, NEG_INF: sign | infinity}[value]
    if value == 0:
        return sign if negative_zero else 0
    negative, size = value < 0, abs(value)
    if isinstance(size, Decimal) and abs(size.adjusted()) > 400:
        # Beyond every format, and too large or small to become a fraction.
        return (sign if negative else 0) | (infinity if size > 1 else 0)
    size = Fraction(size)
    exp = size.numerator.bit_length() - size.denominator.bit_length()
    if Fraction(2) ** exp > size:
        exp -= 1
    lowest = 2 - (1 << (exp_bits - 1))
    unit = max(exp, lowest) - digits + 1
    scaled = size / Fraction(2) ** unit
    whole = scaled.numerator // scaled.denominator
    rest = scaled - whole
    if rest > Fraction(1, 2) or (rest == Fraction(1, 2) and whole % 2 == 1):
        whole += 1
    # A carry out of the mantissa goes into the exponent by itself.
    bits = whole + ((exp - lowest) << (digits - 1) if exp > lowest else 0)
    return min(bits, infinity) | (sign if negative else 0)


def decimal(value):
    if value.denominator == 1:
        return Decimal(value.numerator)
    with localcontext() as context:
        context.prec = 1200
        return Decimal(value.numerator) / Decimal(value.denominator)


def series(first, step):
    """Adds terms until they no longer change the sum. `step` makes a term from the one before and its number."""
    total = term = first
    k = 1
    while True:
        term = step(term, k)
        if total + term == total:
            return total
        total += term
        k += 1


def sin_cos(x):
    quadrant = 0
    if abs(x) > Decimal("0.7"):
        with localcontext() as context:
            context.prec = 400
            quotient = (x / (LONG_PI / 2)).to_integral_value()
            x = x - quotient * (LONG_PI / 2)
            quadrant = int(quotient) % 4
        x = +x
    square = x * x
    sin = series(x, lambda t, k: -t * square / (2 * k * (2 * k + 1)))
    cos = series(Decimal(1), lambda t, k: -t * square / (2 * k * (2 * k - 1)))
    return [(sin, cos), (cos, -sin), (-sin, -cos), (-cos, sin)][quadrant]


def atan(x):
    if x == 0:
        return x
    if x < 0:
        return -atan(-x)
    if x > 1:
        return PI / 2 - atan(1 / x)
    halvings = 0
    while x > Decimal("0.05"):
        x = x / (1 + (1 + x * x).sqrt())
        halvings += 1
    square = x * x
    return 2**halvings * series(x, lambda t, k: -t * square * (2 * k - 1) / (2 * k + 1))


def log1p(x):
    if abs(x) > Decimal("0.01"):
        return (1 + x).ln()
    y = x / (2 + x)
    square = y * y
    return 2 * series(y, lambda t, k: t * square * (2 * k - 1) / (2 * k + 1))


def log(x):
    if x < 0:
        return NAN
    return x.ln() if abs(x - 1) > Decimal("0.01") else log1p(x - 1)


def quotient(a, b):
    return a if isinstance(a, str) else a / b


def exp(x):
    # Everything beyond is out of range for every format.
    if abs(x) > 20000:
        return INF if x > 0 else Decimal(0)
    return x.exp()


def sinh(x):
    if abs(x) > 20000:
        return INF if x > 0 else NEG_INF
    if abs(x) < 1:
        return series(x, lambda t, k: t * x * x / (2 * k * (2 * k + 1)))
    return (x.exp() - (-x).exp()) / 2


def cosh(x):
    return INF if abs(x) > 20000 else (x.exp() + (-x).exp()) / 2


def tanh(x):
    return Decimal(1).copy_sign(x) if abs(x) > 20000 else sinh(x) / cosh(x)


def asin(x):
    if abs(x) >= 1:
        return NAN if abs(x) > 1 else (PI / 2).copy_sign(x)
    return atan(x / ((1 - x) * (1 + x)).sqrt())


def acos(x):
    if abs(x) >= 1:
        return NAN if abs(x) > 1 else Decimal(0) if x > 0 else PI
    angle = atan(((1 - x) * (1 + x)).sqrt() / x)
    return angle if angle > 0 else angle + PI


def asinh(x):
    size = abs(x)
    return log1p(size + x * x / (1 + (1 + x * x).sqrt())).copy_sign(x)


def acosh(x):
    return NAN if x < 1 else log1p((x - 1) + ((x - 1) * (x + 1)).sqrt())


def atanh(x):
    if abs(x) >= 1:
        return NAN if abs(x) > 1 else INF if x > 0 else NEG_INF
    size = abs(x)
    return (log1p(2 * size / (1 - size)) / 2).copy_sign(x)


# The function for numbers other than zero, and its values at zero, at infinity and at minus infinity. `None` at zero is zero with the sign of the operand.
ONE = Decimal(1)
UNARY = {
    "exp": (exp, ONE, INF, 0),
    "exp2": (lambda x: exp(x * LN2), ONE, INF, 0),
    "exp10": (lambda x: exp(x * LN10), ONE, INF, 0),
    "log": (log, NEG_INF, INF, NAN),
    "log2": (lambda x: quotient(log(x), LN2), NEG_INF, INF, NAN),
    "log10": (lambda x: quotient(log(x), LN10), NEG_INF, INF, NAN),
    "sin": (lambda x: sin_cos(x)[0], None, NAN, NAN),
    "cos": (lambda x: sin_cos(x)[1], ONE, NAN, NAN),
    "tan": (lambda x: sin_cos(x)[0] / sin_cos(x)[1], None, NAN, NAN),
    "asin": (asin, None, NAN, NAN),
    "acos": (acos, PI / 2, NAN, NAN),
    "atan": (atan, None, PI / 2, -PI / 2),
    "sinh": (sinh, None, INF, NEG_INF),
    "cosh": (cosh, ONE, INF, INF),
    "tanh": (tanh, None, ONE, -ONE),
    "asinh": (asinh, None, INF, NEG_INF),
    "acosh": (acosh, NAN, INF, NAN),
    "atanh": (atanh, None, NAN, NAN),
    "sqrt": (lambda x: NAN if x < 0 else x.sqrt(), None, INF, NAN),
    "rsqrt": (lambda x: NAN if x < 0 else 1 / x.sqrt(), None, 0, NAN),
    "degrees": (lambda x: x * 180 / PI, None, INF, NEG_INF),
    "radians": (lambda x: x * PI / 180, None, INF, NEG_INF),
}


def unary(name, bits, fmt):
    function, at_zero, at_inf, at_neg_inf = UNARY[name]
    x, negative = decode(bits, fmt)
    if x == 0:
        if name == "rsqrt":
            return encode(NEG_INF if negative else INF, fmt)
        return bits if at_zero is None else encode(at_zero, fmt)
    if isinstance(x, str):
        return encode({NAN: NAN, INF: at_inf, NEG_INF: at_neg_inf}[x], fmt)
    if name == "exp10" and x.denominator == 1 and abs(x) < 400:
        return encode(Fraction(10) ** int(x), fmt)
    # A result that becomes zero keeps the sign of the operand where the function is odd.
    return encode(function(decimal(x)), fmt, negative and at_zero is None)


def power(a, b, fmt):
    (x, negative), (y, _) = decode(a, fmt), decode(b, fmt)
    if y == 0 or x == 1:
        return encode(ONE, fmt)
    if NAN in (x, y):
        return encode(NAN, fmt)
    if isinstance(y, str):
        size = 2 if isinstance(x, str) else abs(x)
        if size == 1:
            return encode(ONE, fmt)
        return encode(INF if (size > 1) == (y == INF) else 0, fmt)
    whole = y.denominator == 1
    minus = negative and whole and y.numerator % 2 == 1
    if isinstance(x, str) or x == 0:
        grows = (x != 0) == (y > 0)
        return encode((NEG_INF if minus else INF) if grows else 0, fmt, minus)
    if negative and not whole:
        return encode(NAN, fmt)
    size = abs(x)
    if whole and abs(y) <= 64:
        result = size ** int(y)
        return encode(-result if minus else result, fmt)
    result = exp(decimal(y) * log(decimal(size)))
    if minus:
        result = NEG_INF if result == INF else -result
    return encode(result, fmt, minus)


def angle(a, b, fmt):
    (y, below), (x, left) = decode(a, fmt), decode(b, fmt)
    if NAN in (x, y):
        return encode(NAN, fmt)
    if isinstance(y, str):
        result = PI / 2 if not isinstance(x, str) else 3 * PI / 4 if left else PI / 4
    elif isinstance(x, str) or y == 0:
        result = PI if left else 0
    elif x == 0:
        result = PI / 2
    else:
        ratio = abs(y) / abs(x)
        if ratio < Fraction(1, 2**100) and not left:
            # The result lies just below the quotient, closer than 80 digits can show.
            result = ratio * (1 - Fraction(1, 2**200))
        else:
            result = atan(decimal(ratio))
            result = PI - result if left else result
    return encode(-result if below else result, fmt, below)


def fused(a, b, c, fmt):
    (x, nx), (y, ny), (z, nz) = decode(a, fmt), decode(b, fmt), decode(c, fmt)
    special = [v for v in (x, y, z) if isinstance(v, str)]
    if special:
        # Doubles follow the same rules, and here the sizes of the finite operands do not matter.
        plain = [float(v) if isinstance(v, str) else (v > 0) - (v < 0) for v in (x, y, z)]
        result = plain[0] * plain[1] + plain[2]
        return encode(NAN if result != result else INF if result > 0 else NEG_INF, fmt)
    exact = x * y + z
    # Only zeros that agree keep a minus sign.
    minus = exact == 0 and x * y == 0 and nx != ny and nz
    return encode(exact, fmt, minus or exact < 0)


def pick(fmt, rng):
    """A value that is special, of any size, or of a size where the functions are interesting."""
    digits, exp_bits = FORMATS[fmt]
    width = digits + exp_bits
    one, infinity = encode(ONE, fmt), encode(INF, fmt)
    kind = rng.randrange(10)
    if kind == 0:
        sign = 1 << (width - 1)
        near_one = [one, one - 1, one + 1, one | sign, encode(Decimal("0.5"), fmt), encode(Decimal(2), fmt)]
        ends = [infinity, infinity - 1, infinity | sign, encode(NAN, fmt)]
        tiny = [0, sign, 1, sign | 1, 2, (1 << (digits - 1)) - 1, 1 << (digits - 1)]
        return rng.choice(near_one + ends + tiny)
    if kind <= 3:
        return rng.getrandbits(width)
    if kind <= 6:
        return encode(Decimal(rng.uniform(-1.2, 1.2)), fmt)
    if kind == 7:
        return encode(Decimal(rng.randrange(-40, 40)), fmt)
    if kind == 8:
        return encode(Decimal(rng.uniform(-800, 800)), fmt)
    return encode(Decimal(rng.uniform(0, 4)) * Decimal(2) ** rng.randrange(-60, 60), fmt)


def main():
    count, rng = int(sys.argv[1]), random.Random(int(sys.argv[2]))
    for name in UNARY:
        for fmt in FORMATS:
            for _ in range(count):
                x = pick(fmt, rng)
                print(f"{name} {fmt} {x:x} {unary(name, x, fmt):x}")
    for fmt in FORMATS:
        for i in range(2 * count):
            x, y = pick(fmt, rng), pick(fmt, rng)
            if i % 4 == 0:
                # A small number to a whole power often has an exact result or one that lies between two numbers.
                n = rng.choice([2, 2, 3, 4, 5, 7, 11])
                bits = (FORMATS[fmt][0] + 1) // n + rng.randrange(2)
                x = encode(Fraction(rng.getrandbits(max(bits, 2)) | 1) * Fraction(2) ** rng.randrange(-6, 6), fmt)
                y = encode(Decimal(n), fmt)
            print(f"pow {fmt} {x:x} {y:x} {power(x, y, fmt):x}")
            print(f"atan2 {fmt} {x:x} {y:x} {angle(x, y, fmt):x}")
            z = pick(fmt, rng)
            if i % 2 == 0:
                # Almost everything cancels, which shows whether the product was exact.
                product = fused(x, y, 0, fmt)
                z = product ^ 1 << (sum(FORMATS[fmt]) - 1)
            print(f"fma {fmt} {x:x} {y:x} {z:x} {fused(x, y, z, fmt):x}")


if __name__ == "__main__":
    main()
