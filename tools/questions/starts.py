"""What a struct starts with that nobody gives, for what it says about itself, its constructors, and every place of it."""

import itertools
import re

PRELUDE = "interface IThing { }\nstruct Base { int c; }\n"
BATCH, NUMBERS = 100, 2

# What stands behind the name of the struct.
CLAIMS = ["", " : IDefaultInitializable", " : IThing", " : Base"]
FIELDS = ["int a; int b;", "int a; int b = 9;", "int a = 8; int b = 9;"]
PLAIN, WITH_DEFAULT = "__init() { a = 50; }", "__init(int x = 7) { a = x + 50; }"
WITH_ARGUMENT, GENERIC = "__init(int x) { a = x + 50; }", "__init<let N : int = 3>() { a = 50; }"
# What stands in the struct, and what in an extension of it. Without a parameter, none may stand in an extension.
CONSTRUCTORS = [("", ""), *((ctor, "") for ctor in (PLAIN, WITH_DEFAULT, WITH_ARGUMENT, GENERIC)), *(("", ctor) for ctor in (WITH_DEFAULT, WITH_ARGUMENT, GENERIC))]
HOLDS, MADE, SELF, GIVEN = "struct Holds@ { PART }", "struct Holds@ { PART __init() { } }", "struct Holds@ : IDefaultInitializable { PART }", "struct Holds@ { PART __init(int x) { } }"
BELOW = "struct Below@ : S { int w = 4; }"
# What is declared beside the struct S, what a function makes, and the value of the type S in that.
WAYS = [
    *(("", way, "v") for way in ("S v;", "S v = {};", "S v = S();", "static S v;", "static S v = {};")),
    *(("", way, "v[1]") for way in ("S v[2];", "S v[2] = {};", "S v[2] = { {}, {} };")),
    *(("", way, "v._1") for way in ("Tuple<int, S> v;", "Tuple<int, S> v = {};")),
    ("static S g@;", "", "g@"),
    ("static S g@[2];", "", "g@[1]"),
    *((f"T make@<T : IDefaultInitializable>() {{ {body} }}", "S v = make@<S>();", "v") for body in ("T t; return t;", "T t = {}; return t;", "return T();")),
    *((beside.replace("PART", "S v;"), "Holds@ h;", "h.v") for beside in (HOLDS, MADE, SELF, SELF.replace("}", "__init() { } }"))),
    *((beside.replace("PART", "S v;"), "Holds@ h = {};", "h.v") for beside in (HOLDS, MADE, SELF)),
    (GIVEN.replace("PART", "S v;"), "Holds@ h = Holds@(1);", "h.v"),
    (HOLDS.replace("PART", "S v;"), "Holds@ h[2] = {};", "h[1].v"),
    (HOLDS.replace("PART", "S v;"), "Tuple<int, Holds@> h = {};", "h._1.v"),
    *((beside.replace("PART", "S v[2];"), "Holds@ h;", "h.v[1]") for beside in (HOLDS, MADE, SELF)),
    (HOLDS.replace("PART", "S v[2];"), "Holds@ h = {};", "h.v[1]"),
    *((beside.replace("PART", "Tuple<int, S> v;"), "Holds@ h;", "h.v._1") for beside in (HOLDS, MADE, SELF)),
    (HOLDS.replace("PART", "Tuple<int, S> v;"), "Holds@ h = {};", "h.v._1"),
    *(("struct Holds@<T> { T v; }", way, "h.v") for way in ("Holds@<S> h;", "Holds@<S> h = {};")),
    *(("struct Holds@<T : IDefaultInitializable> { T v; }", way, "h.v") for way in ("Holds@<S> h;", "Holds@<S> h = {};")),
    *((BELOW, way, "v") for way in ("Below@ v;", "Below@ v = {};")),
    (BELOW.replace("}", "__init() { } }"), "Below@ v;", "v"),
    *((BELOW.replace(": S", ": S, IDefaultInitializable"), way, "v") for way in ("Below@ v;", "Below@ v = {};")),
]


def questions():
    for claim, (own, added), fields in itertools.product(CLAIMS, CONSTRUCTORS, FIELDS):
        struct = f"struct S@{claim} {{ {fields} {own} }}" + (f"\nextension S@ {{ {added} }}" if added else "")
        place = f"{claim.strip(' :') or 'nothing'}, {own or (f'extension {added}' if added else 'no constructor')}"
        for beside, way, v in WAYS:
            around, made = (re.sub(r"\bS\b", "S@", text) for text in (beside, way))
            lines = filter(None, [struct, around, f"void f@() {{ {made} numbers[$] = {v}.a; numbers[$ + 1] = {v}.b; }}"])
            yield place, f"{fields} | {f'{beside} ' if beside else ''}{way}", "\n".join(lines)
