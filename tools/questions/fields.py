"""Whether a struct can be made from its fields when nobody gives one of them, for every kind of that field."""

import re

PRELUDE = """interface IThing { }
interface IPromise : IDefaultInitializable { }
interface IMade { __init(); }
interface IHolds { associatedtype Held; }
struct Holds : IHolds { typedef int Held; }
struct Plain { int c; }
struct Made : IMade { int c; __init() { c = 40; } }
struct Needy { int c; __init(int x) { c = x; } }
struct Promised : IDefaultInitializable { int c; }
struct Around { Needy c; }
[__NonCopyableType] struct Unique<T> { int c; }
"""
BATCH, NUMBERS = 100, 3

SET, SET_TO = "__init() { a = 50; }", "__init(int x) { a = x + 50; }"
OPEN, GENERIC = "__init(int x = 7) { a = x + 50; }", "__init<let N : int = 3>(int x = 7) { a = x + 50; }"
# What a struct is, and its first number. The name `E@` comes before it.
STRUCTS = {
    "struct": "{ int a; }",
    "struct with a value": "{ int a = 4; }",
    "struct with a static variable": "{ int a; static int s; }",
    "struct with a constant": "{ int a; const int c = 3; }",
    "struct with bits": "{ int a; int c : 4; int d : 4; }",
    "struct with an enum": "{ int a; Case@ c; }",
    "struct with a texture": "{ int a; Texture2D<float> c; }",
    "struct with an interface": "{ int a; IThing c; }",
    "struct that conforms": ": IThing { int a; }",
    # Its own constructors.
    "constructor that does nothing": "{ int a; __init() { } }",
    "constructor that only sets values": "{ int a = 4; __init() { } }",
    "constructor": f"{{ int a; {SET} }}",
    "constructor with a default": f"{{ int a; {OPEN} }}",
    "constructor with a parameter": f"{{ int a; {SET_TO} }}",
    "two constructors": f"{{ int a; {SET_TO} {SET} }}",
    "private constructor": f"{{ int a; private {SET} }}",
    "generic constructor": f"{{ int a; {GENERIC} }}",
    "generic constructor, and one with a parameter": f"{{ int a; {GENERIC} {SET_TO} }}",
    "constructor of an extension": f"{{ int a; }}\nextension E@ {{ {OPEN} }}",
    "constructor with a parameter of an extension": f"{{ int a; }}\nextension E@ {{ {SET_TO} }}",
    "constructor with a parameter, and one of an extension": f"{{ int a; {SET_TO} }}\nextension E@ {{ {OPEN.replace('int x', 'float x').replace('x +', 'int(x) +')} }}",
    # What it promises.
    "promise": ": IDefaultInitializable { int a; }",
    "promise of an interface": ": IPromise { int a; }",
    "promise, and a generic constructor": f": IDefaultInitializable {{ int a; {GENERIC} }}",
    "promise, and a constructor": f": IDefaultInitializable {{ int a; {SET} }}",
    # What it inherits from.
    "base": ": Plain { int a; }",
    "base, and a constructor": f": Plain {{ int a; {SET} }}",
    "base, and a generic constructor": f": Plain {{ int a; {GENERIC} }}",
    "base with a constructor": ": Made { int a; }",
    "base with a constructor with a parameter": ": Needy { int a; }",
    "base with a constructor, and its own": f": Made {{ int a; {SET} }}",
    "base with a promise": ": Promised { int a; }",
    "base with a field that needs a value": ": Around { int a; }",
    "base above which there is a constructor": ": Above@ { int a; }",
    # Who sees its variables.
    "private field": "{ int a; private int c; }",
    "private field with a value": "{ int a; private int c = 3; }",
    "private field that needs a value": "{ int a; private Needy c; }",
    "private field that needs a value, and a base": ": Plain { int a; private Needy c; }",
    "private static variable": "{ int a; private static int s; }",
    # What its fields are.
    "field that needs a value": "{ int a; Needy c; }",
    "field that has a value": "{ int a; Needy c = Needy(3); }",
    "field that nothing copies": "{ int a; Unique<int> c; }",
    "field that nothing copies, and a generic constructor": f"{{ int a; Unique<int> c; {GENERIC} }}",
    "static variable that needs a value": "{ int a; static Needy s; }",
    "static variable of its own type": "{ int a; static E@ s; }",
    "constant that needs a value": "{ int a; const Needy c = Needy(3); }",
    "field with a constructor": "{ int a; Made c; }",
    "field with an Optional": "{ int a; Optional<int> c; }",
    "array of structs with a constructor": "{ int a; Made c[2]; }",
    "tuple with a struct with a constructor": "{ int a; Tuple<int, Made> c; }",
}
# What is declared for a type, its name, and how the first number in `{}` of this type is read. Nothing reads what says nothing here.
TYPES = {
    "number": ("", "int", "{}"),
    "vector": ("", "int2", "{}.x"),
    "matrix": ("", "int2x2", "{}[0][0]"),
    "enum": ("", "Case@", "int({})"),
    "atomic number": ("", "Atomic<int>", ""),
    "interface": ("", "IThing", ""),
    "texture": ("", "Texture2D<float>", ""),
    "sampler": ("", "SamplerState", ""),
    "buffer": ("", "RWStructuredBuffer<int>", ""),
    "buffer of bytes": ("", "RWByteAddressBuffer", ""),
    "constant buffer": ("", "ConstantBuffer<Plain>", ""),
    "parameter block": ("", "ParameterBlock<Plain>", ""),
    "descriptor": ("", "DescriptorHandle<Texture2D<float>>", ""),
    "ray query": ("", "RayQuery<RAY_FLAG_NONE>", ""),
    "Optional": ("", "Optional<int>", "int({}.hasValue)"),
    "empty struct": ("struct E@ { }", "E@", ""),
    "struct with only a static variable": ("struct E@ { static int s; }", "E@", ""),
    "struct with only a constant": ("struct E@ { const int c = 3; }", "E@", "{}.c"),
    "struct with only a private field": ("struct E@ { private int a; int get() { return a; } }", "E@", "{}.get()"),
    "struct with only a private field with a value": ("struct E@ { private int a = 4; int get() { return a; } }", "E@", "{}.get()"),
    "public struct": ("public struct E@ { int a; Needy c; }", "E@", "{}.a"),
    "public struct with public bits": ("public struct E@ { public int a; public int c : 4; }", "E@", "{}.a"),
    "struct that nothing copies": ("[__NonCopyableType] struct E@ { int a; }", "E@", "{}.a"),
    "generic struct": ("struct E@<T> { T a; }", "E@<int>", "{}.a"),
    "generic struct with a constructor": (f"struct E@<T> {{ int a; {SET} }}", "E@<int>", "{}.a"),
    "generic struct that nothing copies": ("[__NonCopyableType] struct E@<T> { int a; }", "E@<int>", "{}.a"),
    "generic struct with its argument": ("struct E@<T> { T a; }", "E@<Needy>", "{}.a.c"),
    "generic struct with an array of its argument": ("struct E@<T> { T a[2]; }", "E@<Needy>", "{}.a[1].c"),
    "generic struct with a promise of its argument": ("struct E@<T : IMade> { T a; }", "E@<Made>", "{}.a.c"),
    "generic struct with a type of its argument": ("struct E@<T : IHolds> { T.Held a; }", "E@<Holds>", "{}.a"),
    "generic struct with an array of numbers": ("struct E@<let N : int> { int a[N]; }", "E@<2>", "{}.a[1]"),
    "generic struct with an array of structs with a constructor": ("struct E@<let N : int> { Made a[N]; }", "E@<2>", "{}.a[1].c"),
    "generic struct with a vector": ("struct E@<let N : int> { vector<int, N> a; }", "E@<2>", "{}.a.x"),
    "generic struct with a matrix": ("struct E@<let N : int> { matrix<int, N, 2> a; }", "E@<2>", "{}.a[0][0]"),
    **{name: (f"struct E@ {text}", "E@", "{}.a") for name, text in STRUCTS.items()},
}
# What a constructor does. A struct that is made from its fields leaves `b` and `ran@` as they are.
RUNS = "{ b = int(x) + 70; ran@ = 1; }"
CTOR = f"__init<let N : int = 3>(int x = 3) {RUNS}"
JUST_RUNS = CTOR.replace("b = int(x) + 70; ", "")
STRUCT = f"struct S@ {{ int b = 13; FIELD {CTOR} }}"
ALL_WAYS, WAYS = ("S v;", "S v = {};", "S v = S();", "S v = { 1 };", "S v = S(1);", "S v = (S)0;"), ("S v;", "S v = {};", "S v = S(1);")
# The field `k` with a type E, what is declared for it, the value of that type, the struct S around the field, and the ways to make S.
PLACES = {
    "field": ("", "E k;", "v.k", STRUCT, ALL_WAYS),
    "array": ("", "E k[2];", "v.k[1]", STRUCT, WAYS),
    "tuple": ("", "Tuple<int, E> k;", "v.k._1", STRUCT, WAYS),
    "field of a struct": ("struct Has@ { E k; }", "Has@ k;", "v.k.k", STRUCT, WAYS),
    "array of structs with the field": ("struct Has@ { E k; }", "Has@ k[2];", "v.k[1].k", STRUCT, WAYS),
    "field of the base": ("", "E k;", "v.k", f"struct Base@ {{ FIELD }}\nstruct S@ : Base@ {{ int b = 13; {CTOR} }}", WAYS[1:]),
    "field of a struct with a promise": ("", "E k;", "v.k", STRUCT.replace("S@", "S@ : IDefaultInitializable"), WAYS[1:]),
    "field of a struct with an extension": ("", "E k;", "v.k", f"struct S@ {{ int b = 13; FIELD }}\nextension S@ {{ __init(float x) {RUNS} }}", WAYS[2:]),
}
# Where both refuse every question: what would call a constructor that nobody may call, and arrays of what the host binds one by one.
REFUSED = {
    "private constructor": [place for place in PLACES if place not in ("field", "array")],
    "parameter block": ("array", "array of structs with the field"),
}
# What the struct S looks like when something else than the type of a field decides, and the first number in the field that matters.
SHAPES = {
    **{
        name + where: (struct.replace("FIELD", field), value)
        for where, struct in (("", PLACES["field"][3]), (" of the base", PLACES["field of the base"][3]))
        for name, field, value in (
            ("field with a value", "Needy k = Needy(3);", "v.k.c"),
            ("array with a value", "Needy k[2] = { Needy(3), Needy(4) };", "v.k[1].c"),
            ("static variable", "static Needy k;", ""),
            ("constant", "const Needy k;", ""),
            ("constant with a value", "const Needy k = Needy(3);", "v.k.c"),
            ("field that nothing changes", "let k : Needy;", ""),
            ("private field", "private Needy k;", ""),
            ("bits", "int k : 4; int l : 4;", "v.k"),
            ("field behind one that needs a value", "Needy j; int k;", "v.k"),
            ("field before one that needs a value", "int k; Needy j;", "v.k"),
        )
    },
    "no other field": (STRUCT.replace("FIELD ", ""), ""),
    # Nothing is left to do for a constructor from the fields.
    "no field": (f"struct S@ {{ {JUST_RUNS} }}", ""),
    "only a static variable": (f"struct S@ {{ static int s = 4; {JUST_RUNS} }}", ""),
    "only a constant": (f"struct S@ {{ const int b = 13; {JUST_RUNS} }}", ""),
    "only bits": (f"struct S@ {{ int b : 8; int c : 8; {CTOR} }}", "v.c"),
    "only a private field": (STRUCT.replace("int b", "private int b").replace("FIELD", "int get() { return b; }"), ""),
    "only the field of its base": (f"struct Base@ {{ int a; }}\nstruct S@ : Base@ {{ {JUST_RUNS} }}", "v.a"),
    "only a private field of its base": (f"struct Base@ {{ private int a = 4; int c() {{ return a; }} }}\nstruct S@ : Base@ {{ {JUST_RUNS} }}", "v.c()"),
    "promise": (STRUCT.replace("S@", "S@ : IDefaultInitializable").replace("FIELD ", ""), ""),
    "interface": (STRUCT.replace("S@", "S@ : IThing").replace("FIELD ", ""), ""),
    "base without a field": (f"struct Base@ {{ }}\nstruct S@ : Base@ {{ int b = 13; {CTOR} }}", ""),
    **{f"base {name}": (f"struct S@ : {name} {{ int b = 13; {CTOR} }}", "v.c") for name in ("Plain", "Made", "Needy", "Promised")},
    **{f"base below {name}": (f"struct Above@ : {name} {{ int d; }}\nstruct S@ : Above@ {{ int b = 13; {CTOR} }}", "v.c") for name in ("Made", "Needy", "Promised")},
    "base with a generic constructor": (f"struct Base@ {{ int a; {GENERIC} }}\nstruct S@ : Base@ {{ int b = 13; {CTOR} }}", "v.a"),
    "base with a constructor of an extension": (f"struct Base@ {{ int a; }}\nextension Base@ {{ {OPEN} }}\nstruct S@ : Base@ {{ int b = 13; {CTOR} }}", "v.a"),
    "base that fewer see": (f"struct Base@ {{ Needy k; }}\npublic struct S@ : Base@ {{ public int b = 13; public {CTOR} }}", ""),
    "base with a field that fewer see": (f"public struct Base@ {{ Needy k; }}\nstruct S@ : Base@ {{ int b = 13; {CTOR} }}", ""),
    "the argument": (f"struct S@<T> {{ int b = 13; T k; {CTOR} }}", "v.k.c"),
    "an array of the argument": (f"struct S@<T> {{ int b = 13; T k[2]; {CTOR} }}", "v.k[1].c"),
}


def questions():
    def text(struct, value, way):
        name, b = ("S@<Needy>" if "S@<T>" in struct else "S@"), "v.get()" if "get()" in struct else "v.b" if "int b" in struct else "0"
        made = re.sub(r"\bS\b", name, way)
        return f"static int ran@ = 0;\n{struct}\nvoid f@() {{ {made} numbers[$] = ran@; numbers[$ + 1] = {b}; numbers[$ + 2] = {value or 0}; }}"

    for shape, (struct, value) in SHAPES.items():
        for way in ALL_WAYS:
            yield shape, way, text(struct, value, way)
    for kind, (declared, name, read) in TYPES.items():
        for used, what in (("Case@", "enum Case@ { A, B }"), ("Above@", "struct Above@ : Made { int d; }")):
            if used in declared + name:
                declared = f"{what}\n{declared}"
        for place, (beside, field, value, struct, ways) in PLACES.items():
            if place in REFUSED.get(kind, ()):
                continue
            around, held = (re.sub(r"\bE\b", name, part) for part in (beside, field))
            for way in ways:
                lines = filter(None, [declared, around, text(struct.replace("FIELD", held), read and read.format(value), way)])
                yield f"{kind} | {place}", way, "\n".join(lines)
