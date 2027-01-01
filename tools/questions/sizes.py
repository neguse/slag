"""What `sizeof` and `alignof` give for a struct with every kind of field, in every place that can ask."""

import itertools
import re

PRELUDE = """enum Kind : uint8_t { One }
struct Plain { int a; bool b; }
struct Idle<X> { int a; bool b; }
struct Holds<X> { X a; bool b; }
struct Number<let N : int> { static int get() { return N; } }
"""
BATCH, NUMBERS = 50, 2

# The struct has a parameter X, which its fields can use.
FIELDS = [
    *("int a; bool b;", "bool a; int b;", "bool a; bool b;", "int8_t a; half b; bool c;", "double a; bool b;", "bool a[3]; int b;"),
    *("bool2 a; int b;", "bool2x2 a; bool b;", "Kind a; bool b;", "int* a; bool b;", "Plain a; bool b;", "Idle<int> a; bool b;"),
    *("functype(int) -> int a; bool b;", "bool a; functype(int) -> int b;", "NullPtr a[2]; bool b;", "bool a; NullPtr b;"),
    *("Holds<int> a; bool b;", "Tuple<bool> a; bool b;", "Tuple<bool, int> a; bool b;", "Optional<bool> a; bool b;", "Optional<int> a; bool b;"),
    *("X a; bool b;", "bool a; X b;", "X a[2]; bool b;", "X* a; bool b;", "Idle<X> a; bool b;", "Idle<X> a[2]; bool b;", "Holds<X> a; bool b;"),
    *("Tuple<X, bool> a; bool b;", "Tuple<Idle<X>, bool> a; bool b;", "Optional<X> a; bool b;", "Optional<Idle<X>> a; bool b;"),
]
ARGUMENTS = ["int", "bool", "float3", "Plain"]
# What is asked about. S is the struct for an argument that is known there, or for the parameter of a generic function.
TYPES = ["S", "S[2]", "Tuple<S, bool>", "Optional<S>", "Idle<S>", "Holds<S>", "D"]
# How it is asked. OF is `sizeof` or `alignof`, and TYPE and ARG are the type and the argument.
WAYS = {
    "known": ("", "OF(TYPE<ARG>)"),
    "generic": ("int OF_@<X>() { return OF(TYPE<X>); }", "OF_@<ARG>()"),
    "parameter": ("int OF_@<T>() { return OF(T); }", "OF_@<TYPE<ARG>>()"),
    "value": ("int OF_@<X>() { TYPE<X> v; return OF(v); }", "OF_@<ARG>()"),
    "argument, known": ("", "Number<OF(TYPE<ARG>)>.get()"),
    "argument, generic": ("int OF_@<X>() { return Number<OF(TYPE<X>)>.get(); }", "OF_@<ARG>()"),
    "static method": ("extension<X> S@<X> { static int OF_() { return OF(This); } }", "S@<ARG>.OF_()"),
    "method": ("extension<X> S@<X> { int OF_() { return OF(this); } }", "s.OF_()"),
}


def questions():
    for (way, (declared, asked)), ty, fields, argument in itertools.product(WAYS.items(), TYPES, FIELDS, ARGUMENTS):
        # Every argument gives the same when no field uses it, and a method only knows its own struct.
        if "X" not in fields and argument != ARGUMENTS[0] or "method" in way and ty != TYPES[0]:
            continue

        def text(of, form):
            named = ty.replace("S", "S@<?>").replace("D", "D@<?>")
            return re.sub(r"TYPE<(\w+)>", lambda m: named.replace("?", m[1]), form.replace("OF", of)).replace("ARG", argument)

        # Without a constructor of its own, upstream cannot make a struct that is derived from one with parameters.
        derived = "struct D@<X> : S@<X> { bool z; __init() {} }" if ty == "D" else ""
        lines = [f"struct S@<X> {{ {fields} }}", derived, *(text(of, declared) for of in ("sizeof", "alignof"))]
        gives = " ".join(f"numbers[$ + {i}] = {text(of, asked)};" for i, of in enumerate(("sizeof", "alignof")))
        yield f"{way}, {ty}", f"{fields} | {argument}", "\n".join([*filter(None, lines), f"void f@() {{ S@<{argument}> s; {gives} }}"])
