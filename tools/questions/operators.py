"""Which types an operator takes, `?:` and `a[i]` among them."""

import itertools

from questions import conversions

PRELUDE, BATCH = conversions.PRELUDE, conversions.BATCH

# No value has the type `void`.
TYPES = [t for t in conversions.TYPES if t != "void"]
# Written numbers and the like, for one of two operands.
VALUES = [
    *("0", "1", "-1", "1u", "3000000000", "1ll", "1ull", "1.5", "1.5h", "1.5l", "true", "nullptr", "none", '"text"', "'a'", "E.A"),
]
BEFORE = ["+", "-", "!", "~", "*", "&", "++", "--"]
BEHIND = ["++", "--"]
BETWEEN = ["+", "-", "*", "/", "%", "&", "|", "^", "<<", ">>", "&&", "||", "==", "!=", "<", ">", "<=", ">="]
# The table of conversions has the plain `=`.
ASSIGNING = ["+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>="]
# What stands on both sides of the colon, for a condition of every type.
CHOICES = ["int", "float", "float2", "float3", "float2x2", "S1"]


def question(place, statement, **operands):
    """A type stands for a parameter that has it, and a value for itself."""
    params = [f"{t} {name}" for name, t in operands.items() if t in TYPES]
    given = {name: name if t in TYPES else t for name, t in operands.items()}
    return place, " | ".join(operands.values()), f"void f@({', '.join(params)}) {{ {statement.format(**given)} }}"


def questions():
    for op, a in itertools.product(BEFORE, TYPES + VALUES):
        yield question(f"{op}a", f"let r = {op} {{a}};", a=a)
    for op, a in itertools.product(BEHIND, TYPES + VALUES):
        yield question(f"a{op}", f"let r = {{a}}{op};", a=a)
    pairs = [*itertools.product(TYPES, TYPES + VALUES), *itertools.product(VALUES, TYPES)]
    for op, (a, b) in itertools.product(BETWEEN, pairs):
        yield question(f"a {op} b", f"let r = {{a}} {op} {{b}};", a=a, b=b)
    for a, b in pairs:
        yield question("a, b", "{a}, {b};", a=a, b=b)
    for op, a, b in itertools.product(ASSIGNING, TYPES, TYPES + VALUES):
        yield question(f"a {op} b", f"{{a}} {op} {{b}};", a=a, b=b)
    for c, a in itertools.product(TYPES + VALUES, CHOICES):
        yield question("c ? a : a", "let r = {c} ? {a} : {a};", c=c, a=a)
    for a, b in (*itertools.product(TYPES, TYPES + conversions.VALUES), *itertools.product(conversions.VALUES, TYPES)):
        yield question("c ? a : b", "bool c = true; let r = c ? {a} : {b};", a=a, b=b)
    for a, i in itertools.product(TYPES, TYPES + VALUES):
        yield question("a[i]", "let r = {a}[{i}];", a=a, i=i)
