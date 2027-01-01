"""What a struct starts with beside every kind of constructor, for every way to make it."""

import itertools
import re

PRELUDE = "struct Two { int x; int y; }\n"
BATCH, NUMBERS = 100, 2

# The fields of the struct, and the first number in them.
FIELDS = {
    **dict.fromkeys(("int a; int b;", "int a; int b = 9;", "int a = 8; int b = 9;", "int a;", "int a = 8;", "float a; int b;"), "a"),
    "Two a; int b = 9;": "a.x",
}
# The parameters of a constructor, and what it gives to the first number.
PARAMETERS = {"": "50", "int x": "x + 50", "int x = 7": "x + 50", "int x, int y": "x + y + 50", "int x, int y = 7": "x + y + 50", "float x": "int(x) + 50"}
# What stands behind `__init`. The last one is also the type of the first parameter, and nothing converts that to an `int`.
GENERIC = ["", "<let N : int = 3>", "<X : __BuiltinArithmeticType = int>", "<X : __BuiltinArithmeticType>"]
# Another constructor beside that one.
ANY = "__init<X : __BuiltinArithmeticType>(X x) { FIRST = 70; }"
# Where the constructor stands, and the name of the struct there.
PLACES = {
    "struct": ("struct S@ { FIELDS CTOR }", "S@"),
    "extension": ("struct S@ { FIELDS }\nextension S@ { CTOR }", "S@"),
    "struct with another one": (f"struct S@ {{ FIELDS {ANY} CTOR }}", "S@"),
    "extension of a struct with another one": (f"struct S@ {{ FIELDS {ANY} }}\nextension S@ {{ CTOR }}", "S@"),
    "extension with another one": (f"struct S@ {{ FIELDS }}\nextension S@ {{ {ANY} CTOR }}", "S@"),
    "struct with the same one": ("struct S@ { FIELDS CTOR }\nextension S@ { CTOR }", "S@"),
    # Each has an interface of its own, or the structs of other questions would get the constructor too.
    "extension of all types": (
        "interface IThing@ { static void set(inout This v, int n); }\n"
        "struct S@ : IThing@ { FIELDS static void set(inout S@ v, int n) { v.FIRST = n; } }\n"
        "extension<T : IThing@> T { CTOR }",
        "S@",
    ),
    "generic struct": ("struct S@<T> { FIELDS CTOR }", "S@<int>"),
    "extension of a generic struct": ("struct S@<T> { FIELDS }\nextension<T> S@<T> { CTOR }", "S@<int>"),
    "extension for one argument": ("struct S@<T> { FIELDS }\nextension S@<int> { CTOR }", "S@<int>"),
    "derived struct": ("struct B@ { int c; }\nstruct S@ : B@ { FIELDS CTOR }", "S@"),
    "extension of a derived struct": ("struct B@ { int c; }\nstruct S@ : B@ { FIELDS }\nextension S@ { CTOR }", "S@"),
    "base": ("struct B@ { FIELDS CTOR }\nstruct S@ : B@ { int c; }", "S@"),
    "extension of the base": ("struct B@ { FIELDS }\nextension B@ { CTOR }\nstruct S@ : B@ { int c; }", "S@"),
}
HOLDS = "struct Holds@ { int w = 4; S v; }"
BELOW = "struct Below@ : S { int w = 4; }"
# What is declared beside the struct S, what a function makes, and the value of the type S in that.
WAYS = [
    *(("", way, "v") for way in ("S v;", "S v = {};", "S v = S();", "S v = { 1 };", "S v = S(1);", "S v = { 1, 2 };", "S v = S(1, 2);")),
    *(("", way, "v") for way in ("S v = { 1.5 };", "S v = S(1.5);", "S v = (S)1;", "S v = (S)0;", "S v = 1;")),
    *(("", way, "v[1]") for way in ("S v[2] = {};", "S v[2] = { { 1 }, { 1 } };")),
    *((HOLDS, way, "h.v") for way in ("Holds@ h;", "Holds@ h = {};", "Holds@ h = { 1 };", "Holds@ h = { 1, 2, 3 };", "Holds@ h = (Holds@)0;")),
    *((BELOW, way, "v") for way in ("Below@ v;", "Below@ v = {};", "Below@ v = { 1, 2 };")),
    ("struct Holds@ { S v[2]; }", "Holds@ h = {};", "h.v[1]"),
    ("struct Holds@ { S v; __init() { } }", "Holds@ h;", "h.v"),
    ("", "Tuple<int, S> t = {};", "t._1"),
    ("", "Tuple<int, S> t[2] = {};", "t[1]._1"),
]


def questions():
    for (place, (struct, name)), (fields, first), params, generic in itertools.product(PLACES.items(), FIELDS.items(), PARAMETERS, GENERIC):
        value = PARAMETERS[params]
        if generic == GENERIC[-1]:
            if not params.startswith("int x"):
                continue
            params, value = params.replace("int x", "X x", 1), value.replace("x", "20", 1)
        sets = f"T.set(this, {value});" if place == "extension of all types" else f"{first} = {value};"
        ctor = f"__init{generic}({params}) {{ {sets} }}"
        declared = struct.replace("FIELDS", fields).replace("CTOR", ctor).replace("FIRST", first)
        for beside, way, v in WAYS:
            # The names of the tuple and of the structs beside it have no such letter alone.
            around, made = (re.sub(r"\bS\b", name, text) for text in (beside, way))
            b = f"{v}.b" if " b" in fields else "0"
            lines = filter(None, [declared, around, f"void f@() {{ {made} numbers[$] = int({v}.{first}); numbers[$ + 1] = {b}; }}"])
            yield place, f"{fields} | {ctor} | {f'{beside} ' if beside else ''}{way}", "\n".join(lines)
