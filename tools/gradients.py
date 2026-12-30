"""Compares the derivatives of functions that are made at random with those that this program computes by itself.

    python3 tools/gradients.py [--slagc <path>] [--slangc <path>] [--programs <number>] [--first <number>] [--keep <folder>]

Each program has a few functions that call each other, with branches, loops, structs, arrays and matrices.
Some functions give the derivative of another one, so that second derivatives are tried too.
The shader stores what the last function gives, the derivative in one direction, and the gradient that goes back from all results.
This program runs the same functions with numbers that know their derivatives, and how far 32-bit floats can be from them.
So nothing here depends on how a compiler makes derivatives, and a rule that is wrong in both directions shows up too.
Only two rules come from the language instead of mathematics: the second argument of `fmod` has no derivative, and a function without a derivative leaves the one of a variable that it changes as it was.
When a result is wrong, or slag refuses a program, upstream's compiler says what it makes of it, if there is one.
A result that is right as soon as the program computes with 64-bit floats is shown, but it is no error: on the way back, large numbers can cancel each other out that do not come up on the way forward, which this program takes.
A number stands for one program, which is the same on every machine.
Upstream's compiler is the one in the folder SLANG_BIN if no other is given.
The exit code is 1 when a value is wrong, or when slag refuses a program.
"""

import argparse
import collections
import functools
import math
import multiprocessing
import os
import pathlib
import re
import struct
import subprocess
import sys
import tempfile

from dice import Dice

ROOT = pathlib.Path(__file__).resolve().parent.parent

# Numbers.

# How far a 32-bit float can be from the number that it stands for, in parts of the number.
UNIT = 2.0**-24
# A result may be this many times as far from the right one as rounding alone would bring it.
SLACK = 16


class Doubt(Exception):
    """The result depends on how a machine rounds, so that two right answers can differ."""


class Number:
    """What the two kinds of numbers have in common. A plain Python number can stand on the other side, and is exact."""

    __slots__ = ()

    def __add__(self, o):
        a, b = alike(self, o)
        return a.plus(b)

    def __mul__(self, o):
        a, b = alike(self, o)
        return a.times(b)

    def __truediv__(self, o):
        a, b = alike(self, o)
        return a.over(b)

    def __sub__(self, o):
        return self + -o

    def __rsub__(self, o):
        return -self + o

    def __rtruediv__(self, o):
        b, a = alike(self, o)
        return a.over(b)

    __radd__ = __add__
    __rmul__ = __mul__


class Num(Number):
    """A number, and how far a computation with 32-bit floats can be from it."""

    __slots__ = ("v", "e")
    depth = 0

    def __init__(self, v, e=0.0):
        self.v, self.e = v, e

    @staticmethod
    def rounded(v, e):
        if not abs(v) < 1e8:
            raise Doubt("a number is too large")
        return Num(v, e + UNIT * abs(v))

    def plus(self, o):
        return Num.rounded(self.v + o.v, self.e + o.e)

    def times(self, o):
        return Num.rounded(self.v * o.v, abs(self.v) * o.e + abs(o.v) * self.e)

    def over(self, o):
        q = self.v / o.v
        return Num.rounded(q, (self.e + abs(q) * o.e) / abs(o.v))

    def __neg__(self):
        return Num(-self.v, self.e)


class Dual(Number):
    """A number and its derivatives, each of which can be such a number again. A derivative that is missing is 0."""

    __slots__ = ("v", "d", "depth")

    def __init__(self, v, d):
        self.v = v if isinstance(v, Number) else Num(v)
        self.d, self.depth = d, self.v.depth + 1

    def plus(self, o):
        d = dict(self.d)
        for k, x in o.d.items():
            d[k] = d[k] + x if k in d else x
        return Dual(self.v + o.v, d)

    def times(self, o):
        return chain(self.v * o.v, (o.v, self), (self.v, o))

    def over(self, o):
        q = self.v / o.v
        return chain(q, (1.0 / o.v, self), (-(q / o.v), o))

    def __neg__(self):
        return Dual(-self.v, {k: -x for k, x in self.d.items()})


def alike(a, b):
    """Two numbers with as many derivatives of derivatives. What had fewer has none of the others."""
    a, b = (x if isinstance(x, Number) else Num(x) for x in (a, b))
    while a.depth < b.depth:
        a = Dual(a, {})
    while b.depth < a.depth:
        b = Dual(b, {})
    return a, b


def chain(v, *parts):
    """The value `v` of a function whose derivative for each argument is known."""
    d = {}
    for partial, x in parts:
        for k, y in x.d.items():
            y = partial * y
            d[k] = d[k] + y if k in d else y
    return Dual(v, d)


def function(f, derivative):
    """A function of one number. `derivative` gets the number and the result."""

    def run(x):
        if isinstance(x, Dual):
            y = run(x.v)
            return chain(y, (derivative(x.v, y), x))
        if isinstance(x, Num):
            y = f(x.v)
            # Nobody promises that these functions are rounded as well as a sum.
            return Num.rounded(y, abs(derivative(x.v, y)) * x.e + 4 * UNIT * (1 + abs(y)))
        return f(x)

    return run


sin = function(math.sin, lambda x, y: cos(x))
cos = function(math.cos, lambda x, y: -sin(x))
tan = function(math.tan, lambda x, y: 1.0 + y * y)
sinh = function(math.sinh, lambda x, y: cosh(x))
cosh = function(math.cosh, lambda x, y: sinh(x))
tanh = function(math.tanh, lambda x, y: 1.0 - y * y)
exp = function(math.exp, lambda x, y: y)
log = function(math.log, lambda x, y: 1.0 / x)
sqrt = function(math.sqrt, lambda x, y: 0.5 / not_small(y))
asin = function(math.asin, lambda x, y: 1.0 / sqrt(1.0 - x * x))
acos = function(math.acos, lambda x, y: -(1.0 / sqrt(1.0 - x * x)))
atan = function(math.atan, lambda x, y: 1.0 / (1.0 + x * x))


def base(x):
    """The number without its derivatives, and how far a machine can be from it."""
    while isinstance(x, Dual):
        x = x.v
    return (x.v, x.e) if isinstance(x, Num) else (float(x), 0.0)


def not_small(x):
    """A number that is not close to 0, where the language keeps the derivatives of some functions from getting too large."""
    if abs(base(x)[0]) < 1e-3:
        raise Doubt("a number is too close to 0")
    return x


def not_large(x):
    """A number whose exponential fits into a float together with its square, as the derivatives of some functions need it."""
    if abs(base(x)[0]) > 40:
        raise Doubt("a number is too large")
    return x


def less(a, b):
    (a, far), (b, away) = base(a), base(b)
    if far + away and abs(a - b) <= SLACK * (far + away) + 1e-5:
        raise Doubt("a comparison is too close")
    return a < b


def floor(x):
    v, e = base(x)
    if e and abs(v - round(v)) <= SLACK * e + 1e-5:
        raise Doubt("a number is too close to an integer")
    return float(math.floor(v))


def ceil(x):
    return -floor(-x)


def trunc(x):
    return ceil(x) if base(x)[0] < 0 else floor(x)


def without(x):
    """A value without any derivatives."""
    if isinstance(x, list):
        return [without(v) for v in x]
    return Dual(without(x.v), {}) if isinstance(x, Dual) else x


def shifted(x):
    """What a function without a derivative leaves in a variable: another number, and the derivative that was there."""
    if isinstance(x, Dual):
        return Dual(shifted(x.v), x.d)
    return x * 0.5 + 1.0


def fmod(x, y):
    """The language has no derivative for the second argument, which has one for a mathematician."""
    return x - without(y) * trunc(x / y)


def is_first(a, b):
    """Whether `a` is the smaller one. Between equal numbers, nobody can say whose derivative counts."""
    if base(a)[0] == base(b)[0] and (isinstance(a, Dual) or isinstance(b, Dual)):
        raise Doubt("a comparison is too close")
    return less(a, b)


def least(a, b):
    return a if is_first(a, b) else b


def most(a, b):
    return b if is_first(a, b) else a


def clamp(x, low, high):
    return least(most(x, low), high)


def absolute(x):
    return -x if is_first(x, 0.0) else x


def lerp(a, b, t):
    return a + (b - a) * t


def smoothstep(a, b, x):
    t = clamp((x - a) / (b - a), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def power(a, b):
    return exp(b * log(a))


def is_negative(x):
    """Whether a number is below 0, for functions that jump there and look at the sign of 0 too."""
    if base(x)[0] == 0:
        raise Doubt("a comparison is too close")
    return less(x, 0.0)


def atan2(y, x):
    if not is_negative(x):
        return atan(y / x)
    return atan(y / x) + (-math.pi if is_negative(y) else math.pi)


def dot(a, b):
    out = a[0] * b[0]
    for x, y in list(zip(a, b))[1:]:
        out = out + x * y
    return out


def length(a):
    return sqrt(dot(a, a))


def normalize(a):
    n = length(a)
    return [x / n for x in a]


def cross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def reflect(i, n):
    twice = 2.0 * dot(n, i)
    return [x - twice * y for x, y in zip(i, n)]


def refract(i, n, eta):
    c = dot(n, i)
    k = 1.0 - eta * eta * (1.0 - c * c)
    if less(k, 0.0):
        return [0.0] * len(i)
    s = eta * c + sqrt(k)
    return [eta * x - s * y for x, y in zip(i, n)]


def transpose(m):
    return [list(row) for row in zip(*m)]


def determinant(m):
    if len(m) == 2:
        return m[0][0] * m[1][1] - m[0][1] * m[1][0]
    return dot(m[0], cross(m[1], m[2]))


# Types and values. A vector and an array are lists, a matrix is a list of its rows, and a struct is a dictionary.
# Nothing changes a value: a store makes a new one, so that two variables never share something.


class Struct:
    def __init__(self, name, fields):
        # The type and the name of each field, and whether it has a derivative.
        self.name, self.fields, self.methods = name, fields, []


Part = collections.namedtuple("Part", "text key ty is_active")


def parts(structs, ty):
    """The parts of a type, one level down."""
    if ty.endswith("]"):
        ty, count = ty[:-1].rsplit("[", 1)
        return [Part(f"[{k}]", k, ty, True) for k in range(int(count))]
    if found := re.fullmatch(r"float(\d)x(\d)", ty):
        return [Part(f"[{k}]", k, f"float{found[2]}", True) for k in range(int(found[1]))]
    if found := re.fullmatch(r"float(\d)", ty):
        return [Part(f".{'xyzw'[k]}", k, "float", True) for k in range(int(found[1]))]
    if ty in structs:
        return [Part(f".{name}", name, ty, is_active) for ty, name, is_active in structs[ty].fields]
    return []


Leaf = collections.namedtuple("Leaf", "text keys ty is_active")


def leaves(structs, ty, text="", keys=(), is_active=True):
    """The numbers in a type."""
    below = parts(structs, ty)
    if not below:
        return [Leaf(text, keys, ty, is_active and ty == "float")]
    return [leaf for p in below for leaf in leaves(structs, p.ty, text + p.text, (*keys, p.key), is_active and p.is_active)]


def get(value, keys):
    """A part of a value. A key that is a tuple stands for several parts of a vector."""
    for k in keys:
        value = [value[i] for i in k] if isinstance(k, tuple) else value[k]
    return value


def changed(value, keys, new):
    if not keys:
        return new
    k, *rest = keys
    copy = dict(value) if isinstance(value, dict) else list(value)
    if isinstance(k, tuple):
        for i, x in zip(k, changed(get(value, [k]), rest, new)):
            copy[i] = x
    else:
        copy[k] = changed(value[k], rest, new)
    return copy


def blank(structs, ty):
    """A value whose numbers are all missing. It is filled before anything reads it."""
    below = parts(structs, ty)
    if not below:
        return None
    if ty in structs:
        return {p.key: blank(structs, p.ty) for p in below}
    return [blank(structs, p.ty) for p in below]


# Programs. Each piece is a text and what it does with the variables of a function.

Expr = collections.namedtuple("Expr", "text run")
Var = collections.namedtuple("Var", "name ty can_write is_active")
Param = collections.namedtuple("Param", "name ty way is_active")

BINARY = {
    "+": lambda a, b: a + b,
    "-": lambda a, b: a - b,
    "*": lambda a, b: a * b,
    "/": lambda a, b: a / b,
}


def each(f, *values):
    """Applies a function of numbers to every part of matrices, vectors and numbers. A number beside a vector stands for all parts."""
    lists = [v for v in values if isinstance(v, list)]
    if not lists:
        return f(*values)
    return [each(f, *(v[k] if isinstance(v, list) else v for v in values)) for k in range(len(lists[0]))]


def safe(x):
    """The number that `(1.5 + x * x)` makes, which is never close to 0."""
    return 1.5 + x * x


# Functions that work on numbers and on every part of a vector: the text for `$0` to `$2`, and what it computes.
UNARY = [
    ("sin($0)", sin),
    ("cos($0)", cos),
    ("tanh($0)", lambda x: tanh(not_large(x))),
    ("atan($0)", atan),
    ("exp(sin($0))", lambda x: exp(sin(x))),
    ("exp(min($0, 1.0))", lambda x: exp(least(x, 1.0))),
    ("exp2(cos($0))", lambda x: exp(cos(x) * math.log(2.0))),
    ("log(1.5 + $0 * $0)", lambda x: log(safe(x))),
    ("log2(1.5 + $0 * $0)", lambda x: log(safe(x)) * (1.0 / math.log(2.0))),
    ("log10(1.5 + $0 * $0)", lambda x: log(safe(x)) * (1.0 / math.log(10.0))),
    ("sqrt(1.5 + $0 * $0)", lambda x: sqrt(safe(x))),
    ("rsqrt(1.5 + $0 * $0)", lambda x: 1.0 / sqrt(safe(x))),
    ("rcp(1.5 + $0 * $0)", lambda x: 1.0 / safe(x)),
    ("asin(0.75 * sin($0))", lambda x: asin(0.75 * sin(x))),
    ("acos(0.75 * cos($0))", lambda x: acos(0.75 * cos(x))),
    ("tan(sin($0))", lambda x: tan(sin(x))),
    ("sinh(sin($0))", lambda x: sinh(sin(x))),
    ("cosh(sin($0))", lambda x: cosh(sin(x))),
    ("abs($0)", absolute),
    ("saturate($0)", lambda x: clamp(x, 0.0, 1.0)),
    ("frac($0)", lambda x: x - floor(x)),
    ("($0 + no_diff floor($0))", lambda x: x + floor(x)),
    ("($0 * no_diff ceil($0))", lambda x: x * ceil(x)),
    ("($0 - no_diff trunc($0))", lambda x: x - trunc(x)),
    ("($0 * sign($0))", lambda x: x * (-1.0 if less(x, 0.0) else 1.0 if less(0.0, x) else 0.0)),
    ("radians($0)", lambda x: x * (math.pi / 180.0)),
    ("degrees(0.02 * $0)", lambda x: x * (0.02 * 180.0 / math.pi)),
    ("(-$0)", lambda x: -x),
    # The mark says that no derivative is wanted from functions without one, and changes nothing here.
    ("(no_diff cos($0) * $0)", lambda x: cos(x) * x),
]
MORE = [
    ("min($0, $1)", least),
    ("max($0, $1)", most),
    ("clamp($0, -1.5, $1 * $1)", lambda x, y: clamp(x, -1.5, y * y)),
    ("fmod($0, 1.75)", lambda x, y: fmod(x, 1.75)),
    ("fmod($0, 1.5 + $1 * $1)", lambda x, y: fmod(x, safe(y))),
    ("pow(1.5 + $0 * $0, sin($1))", lambda x, y: power(safe(x), sin(y))),
    ("atan2($0, 1.5 + $1 * $1)", lambda x, y: atan2(x, safe(y))),
    ("atan2($0, $1)", atan2),
    ("($0 / (1.5 + $1 * $1))", lambda x, y: x / safe(y)),
    ("(no_diff step($0, $1) * $1)", lambda x, y: y * (0.0 if less(y, x) else 1.0)),
    ("copysign($0, $1)", lambda x, y: -absolute(x) if is_negative(y) else absolute(x)),
]
THREE = [
    ("mad($0, $1, $2)", lambda x, y, z: x * y + z),
    ("lerp($0, $1, $2)", lerp),
    ("($0 * no_diff smoothstep(-2.0, 1.5 + $1 * $1, $2))", lambda x, y, z: x * without(smoothstep(-2.0, safe(y), z))),
    ("clamp($0, $1 - 1.0, $1 + $2 * $2)", lambda x, y, z: clamp(x, y - 1.0, y + z * z)),
]

# Functions that a random one does not look like: without a derivative, generic, behind an interface, or with a derivative of their own.
FIXED = """\
RWStructuredBuffer<float> result;
StructuredBuffer<float> given;
static const float TABLE[4] = { 0.5, -1.5, 2.0, 0.25 };
float plain(float x) { return x * 0.5 + 1.0; }
void shift(inout float x) { x = x * 0.5 + 1.0; }
void put(out float x, float y) { x = y * 0.5 + 1.0; }
[Differentiable] T blend<T : __BuiltinFloatingPointType>(T a, T b, T t) { T s = T(1) - t; return a * s + b * t; }
[Differentiable] T largest<T : __BuiltinFloatingPointType, let N : int>(vector<T, N> v)
{
    T m = v[0];
    [ForceUnroll] for (int i = 1; i < N; i++) m = max(m, v[i]);
    return m;
}
interface ICurve : IDifferentiable { [Differentiable] float at(float x); }
struct Wave : ICurve
{
    float a;
    [Differentiable] __init(float a) { this.a = a * 2.0; }
    [Differentiable] float at(float x) { return sin(x) * a; }
}
struct Bend : ICurve
{
    float2 a;
    [Differentiable] float at(float x) { return x * x * a.x - a.y; }
}
[Differentiable] Bend operator+(Bend a, Bend b) { return { a.a + b.a.yx }; }
[Differentiable] float along<C : ICurve>(C c, float x) { return c.at(x) + 0.5 * c.at(0.5); }
interface ILine { [Differentiable] float at(float x); }
struct Rise : ILine { float a; [Differentiable] [NoDiffThis] float at(float x) { return x * a; } }
struct Fall : ILine { float2 a; [Differentiable] [NoDiffThis] float at(float x) { return a.x - x * x * a.y; } }
[Differentiable] float chosen(int k, float x)
{
    ILine line = Rise(1.5);
    if (k % 2 == 1) line = Fall(float2(0.5, 0.25));
    return line.at(x);
}
[ForwardDerivative(cube_d)] [BackwardDerivative(cube_b)] float cube(float x) { return x * x * x; }
[Differentiable] DifferentialPair<float> cube_d(DifferentialPair<float> x) { return diffPair(cube(x.p), (3.0 * x.p * x.p + 1.0) * x.d); }
void cube_b(inout DifferentialPair<float> x, float w) { x = diffPair(x.p, (3.0 * x.p * x.p + 1.0) * w); }"""


def wave(a, x):
    return sin(x) * a * 2.0


def bend(a, x):
    return x * x * a[0] - a[1]


# Its derivative is 1 more than the right one, so that a compiler that makes one itself is found out.
cube = function(lambda x: x * x * x, lambda x, y: 3.0 * x * x + 1.0)

# Calls of them and other things that exist for numbers only. `$k` is an integer.
ONLY = [
    ("blend($0, $1, $2)", lambda x, y, z, k: x * (1.0 - z) + y * z),
    ("blend($0, $1, 0.25)", lambda x, y, z, k: x * 0.75 + y * 0.25),
    ("largest(float3($0, $1, $2))", lambda x, y, z, k: most(most(x, y), z)),
    ("along(Wave($0), $1)", lambda x, y, z, k: wave(x, y) + 0.5 * wave(x, 0.5)),
    ("along(Bend(float2($0, $1)) + Bend(float2($1, $2)), $2)", lambda x, y, z, k: (lambda a: bend(a, z) + 0.5 * bend(a, 0.5))([x + z, y + y])),
    ("chosen($k, $0)", lambda x, y, z, k: 0.5 - x * x * 0.25 if k % 2 else x * 1.5),
    ("cube($0)", lambda x, y, z, k: cube(x)),
    ("float(double($0) * double($1))", lambda x, y, z, k: x * y),
    ("float(int($0))", lambda x, y, z, k: trunc(x)),
    ("float($0 > $1)", lambda x, y, z, k: 1.0 if less(y, x) else 0.0),
    ("(TABLE[$k % 4] * $0)", lambda x, y, z, k: [0.5, -1.5, 2.0, 0.25][k % 4] * x),
]


class Function:
    """A function with a body. `method` is the struct it belongs to, whose value is the parameter `this`."""

    def __init__(self, name, params, result, method=None):
        self.name, self.params, self.result, self.method = name, params, result, method
        self.lines, self.body, self.is_mutating = [], None, False
        # Whether it asks for the derivative of another function, itself or in a function that it calls.
        self.is_steep = False

    def run(self, args):
        """The result, and what stands in every parameter at the end."""
        env = {p.name: a for p, a in zip(self.params, args)}
        signal = self.body(env)
        result = signal[1] if isinstance(signal, tuple) else None
        return result, [env[p.name] for p in self.params]

    @property
    def is_pure(self):
        return all(p.way == "" for p in self.params) and self.result != "void"


# How many loops are around a statement, and the words that leave or repeat what is around it.
Inside = collections.namedtuple("Inside", "loops words")
OUTSIDE = Inside(0, ())


class Maker:
    """Makes a program."""

    def __init__(self, number):
        self.r = Dice(number)
        self.structs, self.functions, self.names = {}, [], 0
        # Whether the function that is being made calls one that asks for a derivative.
        self.is_steep = False
        # What the shader can read, starting with a few numbers that every function can see.
        self.given = [self.r.randint(-160, 160) / 64 for _ in range(3)]

    # Small choices.

    def chance(self, p):
        return self.r.random() < p

    def fresh(self, stem):
        self.names += 1
        return f"{stem}{self.names}"

    def literal(self):
        return self.r.choice([0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0, -0.5, -1.0, -1.5])

    def types(self):
        """The types that a variable can have, the common ones several times."""
        out = ["float"] * 6 + ["float2", "float3", "float3", "float4", "float[3]", "float2[2]", "float2x2", "float3x3", "float2x3"]
        for name in self.structs:
            out += [name, name, f"{name}[2]"]
        return out

    # Places.

    def places(self, scope, ty, can_write=False):
        """The parts of variables that have a type."""
        out = []

        def look(text, name, keys, here, is_active):
            if here == ty:
                out.append((text, name, keys, is_active))
            for p in parts(self.structs, here):
                look(text + p.text, name, (*keys, p.key), p.ty, is_active and p.is_active)

        for v in scope:
            if v.can_write or not can_write:
                look(v.name, v.name, (), v.ty, v.is_active)
        return out

    def place(self, scope, ty, can_write=False):
        """One of them, where an index may be computed. Gives its text, its variable, what finds it, and whether it has a derivative."""
        if ty in ("float2", "float3", "float4") and self.chance(0.2):
            # Several parts of a vector, none of them twice, so that all can be written.
            size, whole = int(ty[-1]), self.r.randint(int(ty[-1]), 4)
            if found := self.place(scope, f"float{whole}", can_write):
                order = tuple(self.r.sample(range(whole), size))
                text, name, keys, is_active = found
                return f"{text}.{''.join('xyzw'[k] for k in order)}", name, lambda env: (*keys(env), order), is_active
        all_places = self.places(scope, ty, can_write)
        if not all_places:
            return None
        # A large variable has many parts, and the other variables count too.
        name = self.r.choice(sorted({p[1] for p in all_places}))
        text, name, keys, is_active = self.r.choice([p for p in all_places if p[1] == name])
        finders = [lambda env, k=k: k for k in keys]
        indexes = self.places(scope, "int")
        if indexes and self.chance(0.3):
            here = next(v.ty for v in scope if v.name == name)
            rebuilt = name
            for n, k in enumerate(keys):
                below = parts(self.structs, here)
                part = next(p for p in below if p.key == k)
                if isinstance(k, int) and self.chance(0.6):
                    index = self.integer(scope)
                    count = len(below)
                    rebuilt += f"[{index.text} % {count}]"
                    finders[n] = lambda env, index=index, count=count: index.run(env) % count
                else:
                    rebuilt += part.text
                here = part.ty
            text = rebuilt
        return text, name, lambda env: tuple(f(env) for f in finders), is_active

    def read(self, scope, ty):
        found = self.place(scope, ty)
        if found is None:
            return None
        text, name, keys, _ = found
        return Expr(text, lambda env: get(env[name], keys(env)))

    # Values that have no derivative.

    def integer(self, scope):
        """A number that is not negative, so that it can become an index."""
        found = [(text, name, keys) for text, name, keys, _ in self.places(scope, "int")]
        if not found or self.chance(0.1):
            n = self.r.randint(0, 3)
            return Expr(str(n), lambda env: n)
        text, name, keys = self.r.choice(found)
        read = lambda env: get(env[name], keys)
        if self.chance(0.4):
            n = self.r.randint(1, 3)
            return Expr(f"({text} + {n})", lambda env: read(env) + n)
        return Expr(text, read)

    def truth(self, scope, depth):
        kind = self.r.random()
        if kind < 0.25:
            a, n = self.integer(scope), self.r.randint(0, 3)
            op = self.r.choice(["<", ">", "==", "!="])
            run = {"<": lambda a, b: a < b, ">": lambda a, b: a > b, "==": lambda a, b: a == b, "!=": lambda a, b: a != b}[op]
            return Expr(f"({a.text} {op} {n})", lambda env: run(a.run(env), n))
        if kind < 0.35 and depth > 0:
            a, b = self.truth(scope, depth - 1), self.truth(scope, depth - 1)
            if self.chance(0.5):
                return Expr(f"({a.text} && {b.text})", lambda env: a.run(env) and b.run(env))
            return Expr(f"({a.text} || {b.text})", lambda env: a.run(env) or b.run(env))
        if kind < 0.4 and depth > 0:
            a = self.truth(scope, depth - 1)
            return Expr(f"!{a.text}", lambda env: not a.run(env))
        a, b = self.number(scope, 1), self.number(scope, 0)
        if self.chance(0.5):
            return Expr(f"({a.text} < {b.text})", lambda env: less(a.run(env), b.run(env)))
        return Expr(f"({a.text} > {b.text})", lambda env: less(b.run(env), a.run(env)))

    # Numbers, vectors and the rest.

    def value(self, scope, ty, depth):
        if ty == "float":
            return self.number(scope, depth)
        if ty == "int":
            return self.integer(scope)
        if ty == "bool":
            return self.truth(scope, depth)
        if found := re.fullmatch(r"float(\d)", ty):
            return self.vector(scope, int(found[1]), depth)
        if found := re.fullmatch(r"float(\d)x(\d)", ty):
            return self.matrix(scope, int(found[1]), int(found[2]), depth)
        return self.whole(scope, ty, depth)

    def alike(self, scope, ty, depth):
        """What numbers, vectors and matrices have in common, or nothing."""
        below = lambda: self.value(scope, ty, depth - 1)
        beside = lambda: self.value(scope, "float" if self.chance(0.35) else ty, depth - 1)
        kind = self.r.random()
        if kind < 0.45:
            op, a, b = self.r.choice("+-*"), below(), beside()
            if self.chance(0.3):
                a, b = b, a
            f = BINARY[op]
            if a.text.startswith("-"):
                a = Expr(f"({a.text})", a.run)
            return Expr(f"({a.text} {op} {b.text})", lambda env: self.wide(ty, each(f, a.run(env), b.run(env))))
        if kind < 0.72 and "x" not in ty:
            text, f = self.r.choice(UNARY)
            if a := self.simple(scope, ty, depth):
                return Expr(text.replace("$0", a.text), lambda env: each(f, a.run(env)))
        if kind < 0.86 and "x" not in ty:
            text, f = self.r.choice(MORE)
            a, b = self.simple(scope, ty, depth), self.simple(scope, ty, 0)
            return Expr(text.replace("$0", a.text).replace("$1", b.text), lambda env: each(f, a.run(env), b.run(env)))
        if kind < 0.93 and "x" not in ty:
            text, f = self.r.choice(THREE)
            a, b, c = self.simple(scope, ty, depth), self.simple(scope, ty, 0), self.simple(scope, ty, 0)
            text = text.replace("$0", a.text).replace("$1", b.text).replace("$2", c.text)
            return Expr(text, lambda env: each(f, a.run(env), b.run(env), c.run(env)))
        if "x" not in ty:
            c, a, b = self.truth(scope, 1), below(), below()
            return Expr(f"({c.text} ? {a.text} : {b.text})", lambda env: a.run(env) if c.run(env) else b.run(env))
        return below()

    def wide(self, ty, value):
        """The value of an operation between two numbers, spread over a type if that is larger."""
        if isinstance(value, list) or ty == "float":
            return value
        rows = re.fullmatch(r"float(\d)(?:x(\d))?", ty)
        row = lambda n: [value] * int(n)
        return row(rows[1]) if rows[2] is None else [row(rows[2]) for _ in range(int(rows[1]))]

    def simple(self, scope, ty, depth):
        """Something whose text can stand several times."""
        if depth > 1 and self.chance(0.4):
            return self.value(scope, ty, depth - 2)
        return self.read(scope, ty) or self.value(scope, ty, 0)

    def call(self, scope, ty, depth):
        """A call of a function that gives this type and changes nothing."""
        able = [f for f in self.functions if f.result == ty and f.is_pure]
        if not able:
            return None
        f = self.r.choice(able)
        args = self.arguments(scope, f, depth)
        if args is None:
            return None
        texts, runs, _ = args
        self.is_steep |= f.is_steep
        text = self.call_text(f, texts)
        # The derivative goes through all the same, because the function has one.
        return Expr(f"(no_diff {text})" if self.chance(0.1) else text, lambda env: f.run([a(env) for a in runs])[0])

    def call_text(self, f, texts):
        if f.method:
            return f"{texts[0]}.{f.name}({', '.join(texts[1:])})"
        return f"{f.name}({', '.join(texts)})"

    def arguments(self, scope, f, depth):
        """Texts, values and places for the parameters. Nothing when there is no place for one of them."""
        texts, runs, targets, used = [], [], [], set()
        for p in f.params:
            if p.way or p.name == "this":
                rest = [v for v in scope if v.name not in used]
                found = self.place(rest, p.ty, can_write=bool(p.way))
                if found is None or (p.way and not found[3] and p.is_active):
                    return None
                text, name, keys, _ = found
                if p.way:
                    # Two parameters that share a variable have no order in which they write it.
                    used.add(name)
                texts.append(text)
                runs.append(lambda env, name=name, keys=keys: get(env[name], keys(env)))
                targets.append((name, keys) if p.way else None)
                continue
            a = self.value(scope, p.ty, max(depth - 1, 0))
            if p.ty == "float" and not p.is_active:
                a = Expr(f"detach({a.text})", lambda env, a=a: without(a.run(env)))
            texts.append(a.text)
            runs.append(a.run)
            targets.append(None)
        return texts, runs, targets

    def number(self, scope, depth):
        if depth <= 0:
            if self.chance(0.85) and (a := self.read(scope, "float")):
                return a
            if self.chance(0.1):
                n = self.r.randrange(3)
                return Expr(f"given[{n}]", lambda env: Num(self.given[n]))
            c = self.literal()
            return Expr(f"{c}" if c >= 0 else f"({c})", lambda env: Num(c))
        kind = self.r.random()
        if kind < 0.5:
            return self.alike(scope, "float", depth)
        if kind < 0.6:
            text, f = self.r.choice(ONLY)
            numbers = [self.number(scope, depth - 1), self.simple(scope, "float", 0), self.simple(scope, "float", 0)]
            k = self.integer(scope)
            for n, e in enumerate(numbers):
                text = text.replace(f"${n}", e.text)
            return Expr(text.replace("$k", k.text), lambda env: f(*(e.run(env) for e in numbers), k.run(env)))
        if kind < 0.78 and (a := self.call(scope, "float", depth)):
            return a
        n = self.r.choice([2, 3, 4])
        if kind < 0.9:
            v = self.vector(scope, n, depth - 1)
            text, f = self.r.choice(
                [
                    ("length($0)", lambda v: length(v)),
                    ("dot($0, $0)", lambda v: dot(v, v)),
                    ("largest($0)", lambda v: functools.reduce(most, v)),
                ]
            )
            w = self.vector(scope, n, 0)
            if self.chance(0.6):
                return Expr(f"dot({v.text}, {w.text})", lambda env: dot(v.run(env), w.run(env)))
            if self.chance(0.3):
                return Expr(f"distance({v.text}, {w.text})", lambda env: length(each(lambda a, b: a - b, v.run(env), w.run(env))))
            return Expr(text.replace("$0", v.text), lambda env: f(v.run(env)))
        if kind < 0.95:
            n = self.r.choice([2, 3])
            m = self.matrix(scope, n, n, 0)
            return Expr(f"determinant({m.text})", lambda env: determinant(m.run(env)))
        a = self.number(scope, depth - 1)
        if self.chance(0.5):
            return Expr(f"detach({a.text})", lambda env: without(a.run(env)))
        return Expr(f"no_diff plain({a.text})", lambda env: without(a.run(env) * 0.5 + 1.0))

    def vector(self, scope, n, depth):
        ty = f"float{n}"
        if depth <= 0:
            if self.chance(0.7) and (a := self.read(scope, ty)):
                return a
            if self.chance(0.3):
                a = self.number(scope, 0)
                return Expr(f"{ty}({a.text})", lambda env: [a.run(env)] * n)
            return self.pieces(scope, n, 0)
        kind = self.r.random()
        if kind < 0.55:
            return self.alike(scope, ty, depth)
        if kind < 0.63 and (a := self.call(scope, ty, depth)):
            return a
        if kind < 0.72:
            return self.pieces(scope, n, depth - 1)
        if kind < 0.8:
            m = self.r.choice([2, 3, 4])
            if v := self.read(scope, f"float{m}"):
                order = [self.r.randrange(m) for _ in range(n)]
                text = "".join("xyzw"[k] for k in order)
                return Expr(f"{v.text}.{text}", lambda env: [v.run(env)[k] for k in order])
        if kind < 0.9:
            v, w = self.vector(scope, n, depth - 1), self.vector(scope, n, 0)
            s = self.number(scope, 0)
            choices = [
                (f"normalize({v.text} + 2.0)", lambda env: normalize([x + 2.0 for x in v.run(env)])),
                (f"reflect({v.text}, {w.text})", lambda env: reflect(v.run(env), w.run(env))),
                (f"refract({v.text}, {w.text}, {s.text})", lambda env: refract(v.run(env), w.run(env), s.run(env))),
                (f"lerp({v.text}, {w.text}, {s.text})", lambda env: each(lerp, v.run(env), w.run(env), s.run(env))),
            ]
            if n == 3:
                choices += [(f"cross({v.text}, {w.text})", lambda env: cross(v.run(env), w.run(env)))] * 3
            return Expr(*self.r.choice(choices))
        m = self.r.choice([2, 3])
        if n > 3:
            return self.pieces(scope, n, depth - 1)
        v = self.vector(scope, m, 0)
        if self.chance(0.5):
            a = self.matrix(scope, n, m, 0)
            return Expr(f"mul({a.text}, {v.text})", lambda env: [dot(row, v.run(env)) for row in a.run(env)])
        a = self.matrix(scope, m, n, 0)
        return Expr(f"mul({v.text}, {a.text})", lambda env: [dot(v.run(env), column) for column in transpose(a.run(env))])

    def pieces(self, scope, n, depth):
        """A vector out of numbers and smaller vectors."""
        items, left = [], n
        while left:
            size = 1 if left == 1 or self.chance(0.7) or left == n == 2 else self.r.randint(2, min(left, 3) - (left == n and n <= 3))
            items.append((size, self.value(scope, "float" if size == 1 else f"float{size}", depth)))
            left -= size
        text = f"float{n}({', '.join(e.text for _, e in items)})"

        def run(env):
            out = []
            for size, e in items:
                v = e.run(env)
                out += [v] if size == 1 else v
            return out

        return Expr(text, run)

    def matrix(self, scope, rows, columns, depth):
        ty = f"float{rows}x{columns}"
        if depth <= 0:
            if self.chance(0.8) and (a := self.read(scope, ty)):
                return a
            made = [self.vector(scope, columns, 0) for _ in range(rows)]
            return Expr(f"{ty}({', '.join(e.text for e in made)})", lambda env: [e.run(env) for e in made])
        kind = self.r.random()
        if kind < 0.4:
            return self.alike(scope, ty, depth)
        if kind < 0.6:
            a = self.matrix(scope, columns, rows, depth - 1)
            return Expr(f"transpose({a.text})", lambda env: transpose(a.run(env)))
        if kind < 0.8:
            n = self.r.choice([2, 3])
            a, b = self.matrix(scope, rows, n, 0), self.matrix(scope, n, columns, 0)
            return Expr(f"mul({a.text}, {b.text})", lambda env: [[dot(row, column) for column in transpose(b.run(env))] for row in a.run(env)])
        return self.matrix(scope, rows, columns, 0)

    def whole(self, scope, ty, depth):
        """An array or a struct."""
        if self.chance(0.45) and (a := self.read(scope, ty)):
            return a
        if depth > 0 and self.chance(0.4) and (a := self.call(scope, ty, depth)):
            return a
        below = parts(self.structs, ty)
        made = []
        for p in below:
            e = self.value(scope, p.ty, max(depth - 1, 0))
            if not p.is_active and p.ty == "float":
                e = Expr(f"detach({e.text})", lambda env, e=e: without(e.run(env)))
            made.append(e)
        text = f"{{ {', '.join(e.text for e in made)} }}"
        if ty in self.structs:
            return Expr(text, lambda env: {p.key: e.run(env) for p, e in zip(below, made)})
        return Expr(text, lambda env: [e.run(env) for e in made])

    # Statements: lines, and what runs them. It gives nothing, "break", "continue", or what the function returns.

    def block(self, scope, f, size, inside):
        scope = list(scope)
        lines, runs = [], []
        for _ in range(size):
            made = self.statement(scope, f, size, inside)
            if made is None:
                continue
            lines += made[0]
            runs.append(made[1])

        def run(env):
            for one in runs:
                signal = one(env)
                if signal is not None:
                    return signal
            return None

        return lines, run, scope

    def statement(self, scope, f, size, inside):
        kind = self.r.random()
        if kind < 0.28:
            return self.declaration(scope)
        if kind < 0.58:
            return self.store(scope)
        if kind < 0.62:
            return self.plain_call(scope)
        if kind < 0.72:
            return self.call_statement(scope)
        if size <= 1:
            return self.store(scope)
        if kind < 0.86:
            return self.branch(scope, f, size, inside)
        if kind < 0.96 and inside.loops < 2:
            return self.loop(scope, f, size, inside)
        return self.switch(scope, f, inside)

    def depth(self):
        return self.r.choice([0, 1, 1, 2, 2, 3])

    def declaration(self, scope):
        ty = self.r.choice(self.types())
        name = self.fresh("v")
        e = self.value(scope, ty, self.depth())
        # The type of a list is only known from the variable that it goes into.
        is_fixed = not e.text.startswith("{") and self.chance(0.2)
        scope.append(Var(name, ty, not is_fixed, True))

        def run(env):
            env[name] = e.run(env)

        return [f"{f'let {name}' if is_fixed else declared(ty, name)} = {e.text};"], run

    def store(self, scope):
        ty = self.r.choice(["float"] * 4 + self.types())
        found = self.place(scope, ty, can_write=True)
        if found is None:
            return None
        text, name, keys, is_active = found
        is_number = re.fullmatch(r"float\d?(x\d)?", ty)
        if is_number and self.chance(0.5):
            op = self.r.choice("+-*/")
            if op == "/":
                e = self.simple(scope, "float", 0)
                e = Expr(f"(1.5 + {e.text} * {e.text})", lambda env, e=e: safe(e.run(env)))
            else:
                e = self.value(scope, "float" if self.chance(0.2) else ty, self.depth())
            if not is_active:
                e = Expr(f"detach({e.text})", lambda env, e=e: without(e.run(env)))
            f = BINARY[op]

            def run(env):
                # The right side is computed first, and nothing in it changes a variable.
                new, at = e.run(env), keys(env)
                env[name] = changed(env[name], at, each(f, get(env[name], at), new))

            return [f"{text} {op}= {e.text};"], run
        e = self.value(scope, ty, self.depth())
        if not is_active and ty == "float":
            e = Expr(f"detach({e.text})", lambda env, e=e: without(e.run(env)))

        def run(env):
            new, at = e.run(env), keys(env)
            env[name] = changed(env[name], at, new)

        return [f"{text} = {e.text};"], run

    def plain_call(self, scope):
        """A call that gives a variable to a function without a derivative."""
        found = self.place(scope, "float", can_write=True)
        if found is None:
            return None
        text, name, keys, _ = found
        e = self.number(scope, 1)
        is_new = self.chance(0.3)

        def run(env):
            new = without(e.run(env) * 0.5 + 1.0) if is_new else None
            at = keys(env)
            env[name] = changed(env[name], at, new if is_new else shifted(get(env[name], at)))

        return [f"put({text}, {e.text});" if is_new else f"shift({text});"], run

    def call_statement(self, scope):
        """A call that writes to variables."""
        able = [f for f in self.functions if not f.is_pure]
        if not able:
            return self.store(scope)
        f = self.r.choice(able)
        args = self.arguments(scope, f, 1)
        if args is None:
            return self.store(scope)
        texts, runs, targets = args
        self.is_steep |= f.is_steep
        name = None
        if f.result != "void":
            name = self.fresh("v")

        def run(env):
            at = [t and (t[0], t[1](env)) for t in targets]
            result, after = f.run([a(env) for a in runs])
            for t, value in zip(at, after):
                if t:
                    env[t[0]] = changed(env[t[0]], t[1], value)
            if name:
                env[name] = result

        text = self.call_text(f, texts)
        if name:
            scope.append(Var(name, f.result, True, True))
            text = f"{declared(f.result, name)} = {text}"
        return [f"{text};"], run

    def leave(self, scope, f, inside):
        """A jump out of a loop, a `switch` or the function."""
        if inside.words and self.chance(0.6):
            word = self.r.choice(inside.words)
            return [f"{word};"], lambda env: word
        if f.result == "void":
            return ["return;"], lambda env: ("return", None)
        e = self.value(scope, f.result, 1)
        return [f"return {e.text};"], lambda env: ("return", e.run(env))

    def braces(self, lines):
        return ["{", *(f"    {line}" for line in lines), "}"]

    def branch(self, scope, f, size, inside):
        c = self.truth(scope, 1)
        lines, then, inner = self.block(scope, f, self.r.randint(1, size // 2), inside)
        if self.chance(0.3):
            more, last = self.leave(inner, f, inside)
            lines = [*lines, *more]
            first = then

            def then(env):
                signal = first(env)
                return last(env) if signal is None else signal

        out = [f"if ({c.text[1:-1] if c.text[0] == '(' else c.text})", *self.braces(lines)]
        other = None
        if self.chance(0.5):
            lines, other, _ = self.block(scope, f, self.r.randint(1, size // 2), inside)
            out += ["else", *self.braces(lines)]

        def run(env):
            if c.run(env):
                return then(env)
            return other(env) if other else None

        return out, run

    def loop(self, scope, f, size, inside):
        """A loop that ends after a few rounds, whatever its body does."""
        name = self.fresh("i")
        inside = Inside(inside.loops + 1, ("break", "continue"))
        known = [v.name for v in scope if v.name.startswith("k")]
        counting = [*scope, Var(name, "int", False, False)]
        kind, n = self.r.random(), self.r.randint(1, 4)
        body_size = self.r.randint(1, max(size // 2, 1))
        if kind < 0.75:
            up = self.chance(0.8)
            marks = self.r.choice(["", "", "", "[ForceUnroll] "]) if up else f"[MaxIters({n})] "
            bound, count = str(n), lambda env: n
            if up and known and self.chance(0.4):
                # The number of rounds is not known before the shader runs, and never larger than the mark says.
                k = self.r.choice(known)
                marks, bound, count = "[MaxIters(3)] ", f"{k} % 4", lambda env: env[k] % 4
            lines, body, _ = self.block(counting, f, body_size, inside)
            head = f"for (int {name} = 0; {name} < {bound}; {name}++)" if up else f"for (int {name} = {n}; {name} > 0; {name}--)"

            def run(env):
                total = count(env)
                for i in range(total) if up else range(n, 0, -1):
                    env[name] = i
                    signal = body(env)
                    if signal == "break":
                        break
                    if isinstance(signal, tuple):
                        return signal
                return None

            return [f"{marks}{head}", *self.braces(lines)], run
        # The counter changes at the start of the body, so that `continue` cannot skip it.
        c = self.truth(scope, 0)
        lines, body, _ = self.block(counting, f, body_size, inside)
        is_late = kind > 0.9

        def run(env):
            env[name] = 0
            while True:
                if not is_late and not (env[name] < n and c.run(env)):
                    return None
                env[name] += 1
                signal = body(env)
                if signal == "break":
                    return None
                if isinstance(signal, tuple):
                    return signal
                if is_late and not (env[name] < n and c.run(env)):
                    return None

        lines = [f"{name}++;", *lines]
        test = f"{name} < {n} && {c.text}"
        if is_late:
            return [f"int {name} = 0;", f"[MaxIters({n + 1})] do", *self.braces(lines), f"while ({test});"], run
        return [f"int {name} = 0;", f"[MaxIters({n + 1})] while ({test})", *self.braces(lines)], run

    def switch(self, scope, f, inside):
        i = self.integer(scope)
        cases = self.r.sample(range(4), self.r.randint(1, 3))
        # `continue` goes to the loop around it, if there is one, and `break` does not.
        inside = Inside(inside.loops, ("break", *(["continue"] if inside.loops else [])))
        out, bodies, other = [], {}, None
        while cases:
            alike = [cases.pop() for _ in range(self.r.randint(1, min(len(cases), 2)))]
            lines, body, _ = self.block(scope, f, self.r.randint(1, 2), inside)
            bodies.update((c, body) for c in alike)
            out += [*(f"case {c}:" for c in alike), *self.braces([*lines, "break;"])]
        if self.chance(0.6):
            lines, other, _ = self.block(scope, f, self.r.randint(1, 2), inside)
            out += ["default:", *self.braces([*lines, "break;"])]

        def run(env):
            body = bodies.get(i.run(env), other)
            signal = body(env) if body else None
            return None if signal == "break" else signal

        return [f"switch ({i.text})", *self.braces(out)], run

    # Functions and structs.

    def struct(self):
        name = f"S{len(self.structs)}"
        fields = []
        for k in range(self.r.randint(1, 4)):
            ty = self.r.choice(["float"] * 3 + ["float2", "float3", "float[2]", "float2x2", "int", *self.structs])
            fields.append((ty, "abcd"[k], ty != "int" and not (ty == "float" and self.chance(0.15))))
        if not any(is_active for *_, is_active in fields):
            fields.append(("float", "e", True))
        self.structs[name] = Struct(name, fields)

    def function(self, is_last=False):
        r = self.r
        self.is_steep = False
        method = None
        if not is_last and self.structs and self.chance(0.3):
            method = r.choice(list(self.structs))
        params = []
        if method:
            params.append(Param("this", method, r.choice(["", "", "inout"]), True))
        for _ in range(r.randint(1, 3)):
            params.append(Param(self.fresh("p"), r.choice(self.types()), r.choice(["", "", "", "", "inout", "out"]), True))
        if self.chance(0.4):
            params.append(Param(self.fresh("k"), "int", "", False))
        if self.chance(0.1):
            params.append(Param(self.fresh("q"), "float", "", False))
        if all(p.way == "out" or not p.is_active for p in params):
            params.append(Param(self.fresh("p"), "float", "", True))
        gives = any(p.way for p in params)
        result = r.choice([*self.types(), *(["void"] * 4 if gives else [])])
        f = self.body(Function(self.fresh("f" if not method else "m"), params, result, method))
        f.is_mutating = method is not None and params[0].way == "inout"
        f.is_steep = self.is_steep
        self.functions.append(f)
        return f

    def slope(self, f):
        """A function that gives the derivative of another one in a direction that never changes."""
        params = [p._replace(name=self.fresh(p.name[0])) for p in f.params]
        g = Function(self.fresh("g"), params, f.result)
        lines, words, directions = [], [], []
        for p in params:
            directions.append({leaf.keys: self.literal() for leaf in leaves(self.structs, p.ty, is_active=p.is_active) if leaf.is_active})
            if p.is_active:
                name = f"{p.name}_t"
                lines.append(f"{declared(self.differential(p.ty), name)};")
                lines += [f"{name}{leaf.text} = {directions[-1][leaf.keys]};" for leaf in leaves(self.structs, p.ty) if leaf.is_active]
            words.append(f"diffPair({p.name}, {p.name}_t)" if p.is_active else p.name)
        g.lines = [*lines, f"return fwd_diff({f.name})({', '.join(words)}).d;"]

        def run(env):
            args = []
            for p, direction in zip(params, directions):
                value = env[p.name]
                for leaf in leaves(self.structs, p.ty):
                    if leaf.ty == "float":
                        # A constant gets a place for the derivatives outside too, so that nobody takes those in this direction for them.
                        x, _ = alike(get(value, leaf.keys), Dual(0.0, {}))
                        d = {"t": Num(direction[leaf.keys])} if leaf.keys in direction else {}
                        value = changed(value, leaf.keys, Dual(x, d))
                args.append(value)
            result, _ = f.run(args)
            for leaf in leaves(self.structs, f.result):
                x = get(result, leaf.keys)
                result = changed(result, leaf.keys, x.d.get("t", Num(0.0)) if isinstance(x, Dual) else Num(0.0))
            return "return", result

        g.body, g.is_steep = run, True
        self.functions.append(g)
        return g

    def can_be_steep(self, f):
        """Whether `slope` can take this function. What it gives has to be of the same type as the derivative."""
        return f.is_pure and not f.method and not f.is_steep and self.differential(f.result) == f.result

    def body(self, f):
        # Nobody knows what stands in an `out` parameter at the start, so that it gets a value first.
        scope = [Var(p.name, p.ty, bool(p.way) or p.name != "this", p.is_active) for p in f.params if p.way != "out"]
        scope = [v if v.ty != "int" else v._replace(can_write=False) for v in scope]
        lines, first = [], []
        for p in f.params:
            if p.way == "out":
                e = self.value(scope, p.ty, 1)
                if e.text.startswith("{"):
                    # A list is no value outside of a declaration.
                    name = self.fresh("v")
                    lines += [f"{declared(p.ty, name)} = {e.text};", f"{p.name} = {name};"]
                else:
                    lines.append(f"{p.name} = {e.text};")
                first.append((p.name, e))
                scope.append(Var(p.name, p.ty, True, True))
        more, run_block, scope = self.block(scope, f, self.r.choice([1, 2, 3, 4, 6, 8]), OUTSIDE)
        lines += more
        result = None
        if f.result != "void":
            result = self.value(scope, f.result, self.depth())
            if result.text.startswith("{"):
                name = self.fresh("v")
                lines += [f"{declared(f.result, name)} = {result.text};", f"return {name};"]
            else:
                lines.append(f"return {result.text};")

        def run(env):
            for name, e in first:
                env[name] = e.run(env)
            signal = run_block(env)
            if signal is None and result:
                return ("return", result.run(env))
            return signal

        f.body, f.lines = run, lines
        return f

    def text_of(self, f):
        """The declaration of a function."""
        marks = ["[Differentiable]"]
        if f.is_mutating:
            marks.append("[mutating]")
        # They change how a compiler works, and nothing in the results.
        marks += self.r.choice([[], [], [], [], ["[ForceInline]"], ["[PreferRecompute]"], ["[PreferCheckpoint]"]])
        params = []
        for p in f.params:
            if p.name != "this":
                params.append(" ".join(["no_diff"] * (not p.is_active) + [p.way] * bool(p.way) + [declared(p.ty, p.name)]))
        # The type of a function cannot have its lengths behind the name.
        head = f"{' '.join(marks)} {f.result} {f.name}({', '.join(params)})"
        return [head, *self.braces(f.lines)]

    def differential(self, ty):
        """The type of the derivatives of a type."""
        first, *lengths = re.split(r"(?=\[)", ty, maxsplit=1)
        return "".join([f"{first}.Differential" if first in self.structs else first, *lengths])

    def program(self):
        """The text, the numbers that go in, and a list of what has to come out."""
        for _ in range(self.r.randint(0, 2)):
            self.struct()
        for _ in range(self.r.randint(0, 4)):
            able = [f for f in self.functions if self.can_be_steep(f)]
            if able and self.chance(0.3):
                self.slope(self.r.choice(able))
            else:
                self.function()
        f = self.function(is_last=True)
        if self.can_be_steep(f) and self.chance(0.6):
            f = self.slope(f)
        given, expected, lines = self.given, [], []

        def fill(name, ty, choose):
            """Declares a variable and gives a value to each of its numbers that has a derivative, or to all."""
            lines.append(f"{declared(ty, name)};")
            for leaf in leaves(self.structs, ty.replace(".Differential", "")):
                x = choose(leaf)
                if x is not None:
                    word = f"given[{len(given)}]"
                    lines.append(f"{name}{leaf.text} = {word if leaf.ty == 'float' else f'int({word})'};")
                    given.append(x)

        def store(text, value):
            lines.append(f"result[{len(expected)}] = {text};")
            expected.append(value)

        number = lambda: self.r.randint(-160, 160) / 64
        active = lambda: lambda leaf: number() if leaf.is_active else None
        starts, inputs = {}, 0
        args, away = [], {}
        for p in f.params:
            all_leaves = leaves(self.structs, p.ty, is_active=p.is_active)
            value = blank(self.structs, p.ty)
            if p.way != "out":
                chosen = {leaf.keys: float(self.r.randint(0, 3)) if leaf.ty == "int" else number() for leaf in all_leaves}
                fill(f"{p.name}_", p.ty, lambda leaf: chosen[leaf.keys])
                direction = {leaf.keys: number() for leaf in all_leaves if leaf.is_active}
                for leaf in all_leaves:
                    x = int(chosen[leaf.keys]) if leaf.ty == "int" else Num(chosen[leaf.keys])
                    if leaf.is_active:
                        away[inputs], starts[inputs] = direction[leaf.keys], (p.name, leaf)
                        x, inputs = Dual(x, {inputs: Num(1.0)}), inputs + 1
                    value = changed(value, leaf.keys, x)
                if p.is_active:
                    fill(f"{p.name}_d", self.differential(p.ty), lambda leaf: direction.get(leaf.keys))
            args.append(value)
        result, after = f.run(args)
        # Every result with its type, its texts in the original function and its value.
        ends = [(p.name, p.ty, v) for p, v in zip(f.params, after) if p.way]
        if f.result != "void":
            ends.append(("r", f.result, result))

        # The function itself.
        lines += ["{", *(f"{declared(p.ty, p.name)}{'' if p.way == 'out' else f' = {p.name}_'};" for p in f.params)]
        call = f"{'' if f.result == 'void' else 'let r = '}{self.call_text(f, [p.name for p in f.params])};"
        lines.append(call)
        for name, ty, value in ends:
            for leaf in leaves(self.structs, ty):
                store(name + leaf.text, get(value, leaf.keys))
        lines.append("}")
        # Its derivative in one direction.
        lines.append("{")
        for p in f.params:
            if p.way == "out":
                lines.append(f"DifferentialPair<{p.ty}> {p.name};")
            elif p.is_active:
                lines.append(f"var {p.name} = diffPair({p.name}_, {p.name}_d);")
        words = [p.name if p.is_active else f"{p.name}_" for p in f.params]
        lines.append(f"{'' if f.result == 'void' else 'let r = '}fwd_diff({f.name})({', '.join(words)});")
        for name_of_end, ty, value in ends:
            for leaf in leaves(self.structs, ty):
                x = get(value, leaf.keys)
                store(f"{name_of_end}.p{leaf.text}", x)
                if leaf.is_active:
                    store(f"{name_of_end}.d{leaf.text}", weighed(x, away))
        lines.append("}")
        # The gradient for a sum of all results, each with a weight.
        lines.append("{")
        weights = {}
        gradient = collections.defaultdict(list)
        for name_of_end, ty, value in ends:
            for leaf in leaves(self.structs, ty):
                if leaf.is_active:
                    w = weights[name_of_end, leaf.keys] = number()
                    x = get(value, leaf.keys)
                    for k, d in x.d.items() if isinstance(x, Dual) else ():
                        gradient[k].append((w, d))
            fill(f"{name_of_end}_w", self.differential(ty), lambda leaf: weights.get((name_of_end, leaf.keys)))
        words = []
        for p in f.params:
            if p.way == "out":
                words.append(f"{p.name}_w")
            elif p.is_active:
                lines.append(f"var {p.name} = diffPair({p.name}_{f', {p.name}_w' if p.way else ''});")
                words.append(p.name)
            else:
                words.append(f"{p.name}_")
        if f.result != "void":
            words.append("r_w")
        lines.append(f"bwd_diff({f.name})({', '.join(words)});")
        for k, (name_of_start, leaf) in starts.items():
            store(f"{name_of_start}.d{leaf.text}", total(gradient[k]))
        lines.append("}")
        return self.whole_text(lines), given, expected

    def whole_text(self, lines):
        out = [FIXED]
        for s in self.structs.values():
            out += [f"struct {s.name} : IDifferentiable", "{"]
            out += [f"    {'' if is_active or ty == 'int' else 'no_diff '}{declared(ty, name)};" for ty, name, is_active in s.fields]
            for f in self.functions:
                if f.method == s.name:
                    out += [f"    {line}" for line in self.text_of(f)]
            out.append("}")
        for f in self.functions:
            if not f.method:
                out += self.text_of(f)
        out += ['[shader("compute")] [numthreads(1, 1, 1)]', "void test()", *self.braces(lines), ""]
        return "\n".join(out)


def declared(ty, name):
    """A declaration without a value. The lengths of an array stand behind the name."""
    ty, *lengths = re.split(r"(?=\[)", ty, maxsplit=1)
    return f"{ty} {name}{''.join(lengths)}"


def total(terms):
    """The sum of numbers, each with a weight, and how far a machine can be from it."""
    v = math.fsum(w * d.v for w, d in terms)
    return Num(v, sum(abs(w) * (d.e + 4 * UNIT * abs(d.v)) for w, d in terms))


def weighed(x, weights):
    return total([(weights[k], d) for k, d in x.d.items()]) if isinstance(x, Dual) else Num(0.0)


# Compilers.


def run(*command):
    """Whether a compiler does its work, and what it says."""
    try:
        done = subprocess.run([str(c) for c in command], capture_output=True, text=True, errors="replace", stdin=subprocess.DEVNULL, timeout=60)
    except subprocess.TimeoutExpired:
        return False, "error: it takes too long"
    return done.returncode == 0, done.stdout + done.stderr


def error_of(said):
    """The first error, or `None` when the compiler has broken off."""
    found = re.search(r"(?m)^(?:fatal )?error.*", said)
    return found and found[0]


def widened(text):
    """The same program with 64-bit floats. The numbers still come in and go out as they are."""
    buffers, start, rest = text.partition("static const")
    rest = re.sub(r"\bfloat(?=\d|\b)", "double", rest)
    return buffers + start + re.sub(r"(?<![\w.])(\d+\.\d+)(?![\w.])", r"\1l", rest)


def results(slagc, path, given, count, names):
    """The numbers that slag's interpreter stores for a file, or none, and what it says."""
    words = " ".join(struct.pack(">f", x).hex() for x in given)
    plan = path.with_suffix(path.suffix + ".txt")
    plan.write_text(f"slag-job 1\nentry test\ndispatch 1 1 1\nbuffer {names[0]} 4 {len(given)} - - in {words}\nbuffer {names[1]} 4 {count} - - out {' '.join(['0'] * count)}\n")
    is_fine, said = run(slagc, path, "-entry", "test", "-stage", "compute", "-run", plan)
    found = re.search(rf"(?m)^output {names[1]} \S+ (.*)", said)
    if not is_fine or not found:
        return None, said
    return [struct.unpack(">f", bytes.fromhex(w.zfill(8)))[0] for w in found[1].split()], said


def judge(expected, found):
    """The places whose number is wrong, and how many cannot be judged."""
    wrong, unsure = [], 0
    for k, (x, y) in enumerate(zip(expected, found)):
        v, e = base(x)
        limit = SLACK * e + 1e-6 * max(1, abs(v))
        if limit > 0.02 * max(1, abs(v)):
            unsure += 1
        elif not abs(v - y) <= limit:
            wrong.append(k)
    return wrong, unsure


# What `compare` says about a result that only 64-bit floats give.
ONLY_WIDE = "right with 64-bit floats only"


def compare(job):
    """What kind of answer the compilers give to one program, in capitals if it is wrong, and a note about it."""
    args, folder, number = job
    maker = Maker(number)
    try:
        text, given, expected = maker.program()
    except Doubt as why:
        return number, f"nothing to compare: {why}", ""
    except (ArithmeticError, ValueError):
        return number, "nothing to compare: a function is not defined there", ""
    source, hlsl = (folder / f"{number}.{ending}" for ending in ("slang", "hlsl"))
    source.write_text(text)
    ours, said = results(args.slagc, source, given, len(expected), ("given", "result"))
    wrong, unsure = judge(expected, ours) if ours else ([], 0)
    if ours and not wrong and not args.always:
        return number, "right" if not unsure else "right, as far as rounding lets one see", ""

    def note(found):
        shown = [f"[{k}] {found[k]:g}, not {base(expected[k])[0]:g}" for k in judge(expected, found)[0][:3]]
        return "; ".join(shown) or "right"

    if wrong:
        wide = folder / f"{number}-wide.slang"
        wide.write_text(widened(text))
        exact, _ = results(args.slagc, wide, given, len(expected), ("given", "result"))
        if exact and not judge(expected, exact)[0]:
            return number, ONLY_WIDE, note(ours)
    ours_note = note(ours) if ours else error_of(said) or "slag breaks off"
    kind = "WRONG" if ours else "REFUSED"
    if ours and not wrong:
        kind = "right"
    if not args.slangc:
        return number, kind, ours_note
    is_fine, theirs = run(args.slangc, source, "-target", "hlsl", "-entry", "test", "-stage", "compute", "-line-directive-mode", "none", "-o", hlsl)
    if not is_fine:
        why = error_of(theirs) or "upstream breaks off"
        return number, f"{kind}, upstream refuses", f"{ours_note} | {why}"
    theirs, said = results(args.slagc, hlsl, given, len(expected), ("given_0", "result_0"))
    if not theirs:
        return number, f"{kind}, upstream's code cannot run", f"{ours_note} | {error_of(said)}"
    their_note = note(theirs)
    return number, f"{kind}, upstream is {'right' if their_note == 'right' else 'wrong'}", f"{ours_note} | {their_note}"


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--slagc", default=ROOT / "target/release/slagc")
    parser.add_argument("--slangc", default=os.environ.get("SLANG_BIN") and pathlib.Path(os.environ["SLANG_BIN"]) / "slangc")
    parser.add_argument("--programs", type=int, default=2000)
    parser.add_argument("--first", type=int, default=0, help="the number of the first program")
    parser.add_argument("--keep", type=pathlib.Path, help="where to leave all files")
    parser.add_argument("--always", action="store_true", help="ask upstream about the programs that are right, too")
    parser.add_argument("--jobs", type=int, default=os.cpu_count())
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as temporary, multiprocessing.Pool(args.jobs) as pool:
        folder = args.keep or pathlib.Path(temporary)
        folder.mkdir(parents=True, exist_ok=True)
        jobs = [(args, folder, n) for n in range(args.first, args.first + args.programs)]
        rows = pool.map(compare, jobs, chunksize=4)
    for kind, count in sorted(collections.Counter(kind for _, kind, _ in rows).items()):
        print(f"{count:5} {kind}")
    for number, kind, note in rows:
        if kind == ONLY_WIDE:
            print(f"attention: program {number} is {kind}: {note}")
    wrong = [row for row in rows if row[1].startswith(("WRONG", "REFUSED"))]
    for number, kind, note in wrong[:20]:
        print(f"    error: program {number}: {kind.lower()}: {note}")
    sys.exit(bool(wrong))


if __name__ == "__main__":
    main()
