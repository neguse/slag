"""Which arguments the global functions of the library take."""

import collections
import itertools
import os
import pathlib
import re

PRELUDE = """enum E { A, B }
struct S1 { int a; }
"""
BATCH = 250

TYPES = [
    *("bool", "int", "uint", "int64_t", "uint16_t", "half", "float", "double"),
    *("int2", "uint2", "half2", "float2", "bool3", "int3", "uint3", "float3", "double3", "uint4", "float4"),
    *("float2x2", "int2x2", "float[2]", "E", "S1"),
]
VALUES = ["1", "1u", "1.5", "true"]
# With three or four arguments, all but one of them have one of these.
USUAL = ["float", "int", "uint", "half", "float3", "int2", "uint4", "float2x2", "1.5"]
# Nothing but the angle brackets says what these give.
WITH_TYPE = ["bit_cast", "reinterpret"]
MOST = 4


def declared():
    """The public functions in the text of upstream's library, each with the numbers of arguments that it takes."""
    found = collections.defaultdict(set)
    for file in "core.slang", "hlsl.slang":
        text = (pathlib.Path(os.environ["SLAG_UPSTREAM_LIBRARY"]) / file).read_text(encoding="utf-8")
        text = re.sub(r'(?m)//.*|/\*[\s\S]*?\*/|"(?:\\.|[^"\\\n])*"|^[ \t]*#.*', "", text)
        depth, head = 0, ""
        for piece in re.findall(r"[{};]|[^{};]+", text):
            if piece in "{;" and depth == 0:
                add(found, head)
            depth += (piece == "{") - (piece == "}")
            head = piece if depth == 0 and piece not in "{};" else ""
    return found


def add(found, head):
    """Reads what stands before the body of a declaration, if it is that of a function."""
    before = None
    while before != head:
        before, head = head, re.sub(r"\[[^\[\]]*\]|<[^<>]*>", " ", head)
    head = re.sub(r"\b__\w+\s*\([^()]*\)", " ", head)
    function = re.search(r"\w[\s*]+(?!__)([A-Za-z_]\w*)\s*\(([^()]*)\)", head)
    if function and not re.search(r"\b(operator|internal|private)\b", head):
        params = [p for p in function[2].split(",") if p.strip()]
        needed = [p for p in params if "=" not in p]
        found[function[1]].update(range(len(needed), len(params) + 1))


def calls(count):
    """Some arguments that are all the same, except for one."""
    usual = TYPES + VALUES if count <= 2 else USUAL
    some = {(a,) * count: None for a in TYPES + VALUES}
    for a, k, other in itertools.product(usual, range(count), TYPES + VALUES):
        some[(a,) * k + (other,) + (a,) * (count - k - 1)] = None
    return some


def question(name, args):
    params = [f"{a} a{k}" for k, a in enumerate(args) if a not in VALUES]
    given = [a if a in VALUES else f"a{k}" for k, a in enumerate(args)]
    return name, ", ".join(args), f"void f@({', '.join(params)}) {{ {name}({', '.join(given)}); }}"


def questions():
    for name, counts in declared().items():
        for count in range(MOST + 1) if min(counts) <= MOST else ():
            # A wrong number of arguments is one rule for all types.
            for args in calls(count) if count in counts else [("float",) * count]:
                yield question(name, args)
    for name, to, given in itertools.product(WITH_TYPE, TYPES, TYPES + VALUES):
        yield question(f"{name}<{to}>", (given,))
