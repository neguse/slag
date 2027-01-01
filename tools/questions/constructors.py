"""What a struct starts with beside every kind of constructor, for every way to make it."""

import itertools

PRELUDE = "interface IThing { static void set(inout This v, int n); }\n"
BATCH, NUMBERS = 100, 2

FIELDS = ["int a; int b;", "int a; int b = 9;", "int a = 8; int b = 9;", "int a;", "int a = 8;", "float a; int b;"]
# The parameters of a constructor, and the number that it gives to `a`.
PARAMETERS = {"": "50", "int x": "x + 50", "int x = 7": "x + 50", "int x, int y": "x + y + 50", "int x, int y = 7": "x + y + 50", "float x": "int(x) + 50"}
# What stands behind `__init`. The last one is also the type of the first parameter, and nothing converts that to an `int`.
GENERIC = ["", "<let N : int = 3>", "<X : __BuiltinArithmeticType = int>", "<X : __BuiltinArithmeticType>"]
# Another constructor beside that one.
ANY = "__init<X : __BuiltinArithmeticType>(X x) { a = 70; }"
# Where the constructor stands, and the name of the struct there.
PLACES = {
    "struct": ("struct S@ { FIELDS CTOR }", "S@"),
    "extension": ("struct S@ { FIELDS }\nextension S@ { CTOR }", "S@"),
    "struct with another one": (f"struct S@ {{ FIELDS {ANY} CTOR }}", "S@"),
    "extension of a struct with another one": (f"struct S@ {{ FIELDS {ANY} }}\nextension S@ {{ CTOR }}", "S@"),
    "extension with another one": (f"struct S@ {{ FIELDS }}\nextension S@ {{ {ANY} CTOR }}", "S@"),
    "struct with the same one": ("struct S@ { FIELDS CTOR }\nextension S@ { CTOR }", "S@"),
    "extension of all types": ("struct S@ : IThing { FIELDS static void set(inout S@ v, int n) { v.a = n; } }\nextension<T : IThing> T { CTOR }", "S@"),
    "generic struct": ("struct S@<T> { FIELDS CTOR }", "S@<int>"),
    "extension of a generic struct": ("struct S@<T> { FIELDS }\nextension<T> S@<T> { CTOR }", "S@<int>"),
    "extension for one argument": ("struct S@<T> { FIELDS }\nextension S@<int> { CTOR }", "S@<int>"),
    "derived struct": ("struct B@ { int c; }\nstruct S@ : B@ { FIELDS CTOR }", "S@"),
    "extension of a derived struct": ("struct B@ { int c; }\nstruct S@ : B@ { FIELDS }\nextension S@ { CTOR }", "S@"),
    "base": ("struct B@ { FIELDS CTOR }\nstruct S@ : B@ { int c; }", "S@"),
    "extension of the base": ("struct B@ { FIELDS }\nextension B@ { CTOR }\nstruct S@ : B@ { int c; }", "S@"),
}
# How a function makes `v`, a value of the type S.
WAYS = [
    *("S v;", "S v = {};", "S v = S();", "S v = { 1 };", "S v = S(1);", "S v = { 1, 2 };", "S v = S(1, 2);", "S v = { 1.5 };", "S v = S(1.5);"),
    *("S v = (S)1;", "S v = (S)0;", "S v = 1;", "S v[2] = {};", "S v[2] = { { 1 }, { 1 } };"),
]


def questions():
    for (place, (struct, name)), fields, params, generic in itertools.product(PLACES.items(), FIELDS, PARAMETERS, GENERIC):
        value = PARAMETERS[params]
        if generic == GENERIC[-1]:
            if not params.startswith("int x"):
                continue
            params, value = params.replace("int x", "X x", 1), value.replace("x", "20", 1)
        sets = f"T.set(this, {value});" if place == "extension of all types" else f"a = {value};"
        ctor = f"__init{generic}({params}) {{ {sets} }}"
        declared = struct.replace("FIELDS", fields).replace("CTOR", ctor)
        for way in WAYS:
            v = "v[1]" if "[2]" in way else "v"
            b = f"{v}.b" if " b" in fields else "0"
            made = way.replace("S", name)
            yield place, f"{fields} | {ctor} | {way}", f"{declared}\nvoid f@() {{ {made} numbers[$] = int({v}.a); numbers[$ + 1] = {b}; }}"
