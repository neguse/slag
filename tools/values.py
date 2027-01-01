"""Compares what a value starts with that a program does not write, for structs that are made at random.

    python3 tools/values.py [--slagc <path>] [--slangc <path>] [--programs <number>] [--first <number>] [--keep <folder>]

Several rules decide about `T v;`, `T v = {}`, `T v[2] = {}`, `T()`, `(T)0` and the like, and they also depend on constructors, extensions, bases, interfaces and generic arguments.
A shader runs with either value, so nobody notices that it is not the one of upstream's compiler.
Slag's interpreter runs both the program and the HLSL that upstream makes of it, where every value is written out. So it also shows which of upstream's values are undefined.
A number stands for one program, which is the same on every machine.
Upstream's compiler is the one in the folder SLANG_BIN if no other is given.
With SLAG_DXC, a program does not count if DXC cannot read upstream's code for it either.
The exit code is 1 when a value differs, or when only upstream accepts a program and sets every value in it.
"""

import argparse
import collections
import concurrent.futures
import os
import pathlib
import random
import re
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent

# What the interpreter shows for an `int` that nothing has set, and for such a `float` that becomes an `int`.
UNSET = ("cdcdcdcd", "e6464660")
# The warning of upstream for a field that no constructor without arguments can make.
UNMADE = "E41021"
# The buffer that a program writes to has room for this many numbers.
MOST = 64
# This can stand for a parameter that asks for a constructor without arguments.
GIVEN = "public struct Given : IDefaultInitializable { public int given = 2; public __init() { given = 44; } }"
ENUM = "public enum Kind { Zero, One, Two }"
# The value of a field for a type and a number.
VALUES = {
    "int": "{}",
    "float": "{}",
    "int2": "int2({}, 1)",
    "int[2]": "{{ {}, 1 }}",
    "Kind": "Kind.Two",
    "Tuple<int, int>": "makeTuple({}, 1)",
}


class Struct:
    """A struct of the program. `param` is the constraint of its parameter `T`, and `None` when it has none."""

    def __init__(self, r, n, known, see):
        self.name, self.param, self.base = f"S{n}", None, None
        self.is_default = False
        self.fields, self.ctors = [], []
        self.see = see
        if r.random() < 0.18:
            self.param = r.choice(["", "", " : IDefaultInitializable"])
        plain = [k for k in known if k.param is None]
        if plain and r.random() < 0.18:
            self.base = r.choice(plain)
        for i in range(r.randint(1, 3)):
            self.fields.append(self.field(r, f"f{n}{'abc'[i]}", i, see, known))
        number = next((name for _, ty, name, _ in self.fields if ty in ("int", "float")), None)

        def ctor(params, value, generic="", see=see):
            return f"{see}__init{generic}({params}) {{ {f'{number} = {value};' if number else ''} }}"

        value, x = 50 + n, r.random()
        if 0.5 <= x < 0.63:
            self.ctors = [ctor("", value)]
            self.is_default = r.random() < 0.3
        elif 0.63 <= x < 0.72:
            self.ctors = [ctor("int x", f"x + {value}")]
        elif 0.72 <= x < 0.77:
            self.ctors = [ctor("int x = 3", f"x + {value}")]
        elif 0.77 <= x < 0.81:
            self.ctors = [ctor("", value), ctor("int x, int y", "x + y")]
        elif 0.81 <= x < 0.83:
            self.ctors = [ctor("", value, see="private ")]
        elif 0.83 <= x < 0.87:
            self.ctors = [ctor("", value, r.choice(["<let N : int = 3>", "<X : __BuiltinArithmeticType = int>"]))]
        elif 0.87 <= x < 0.91:
            self.ctors = [ctor("X x", f"int(x) + {value}", "<X : __BuiltinArithmeticType>")]
        elif 0.91 <= x < 0.94:
            self.ctors = [ctor("int x = 3", f"x + {value}", "<let N : int = 3>")]
        elif 0.94 <= x:
            self.ctors = [ctor("X x", f"int(x) + {value}", "<X : __BuiltinArithmeticType>"), ctor("", value)]
        # The fields stay a way to make the struct when only extensions have constructors.
        self.is_extended = bool(self.ctors) and not self.is_default and r.random() < 0.3

    def field(self, r, name, i, see, known):
        """How visible a field is, its type, its name and its value."""
        if see and r.random() < 0.2:
            see = ""
        if self.param is not None and i == 0:
            return see, r.choice(["T", "T", "T[2]", "Tuple<int, T>"]), name, None
        if r.random() < 0.45 or not known:
            ty = r.choice(["int", *VALUES])
            return see, ty, name, VALUES[ty].format(r.randint(2, 40)) if r.random() < 0.45 else None
        ty = r.choice(known).used(r, known)
        ty = r.choice([ty] * 7 + [f"{ty}[2]"] * 2 + [f"Tuple<int, {ty}>"])
        return see, ty, name, "{}" if r.random() < 0.15 else None

    def used(self, r, known):
        """The type as code names it, with an argument if the struct needs one."""
        if self.param is None:
            return self.name
        fits = [k.name for k in known if k.param is None and (not self.param or k.is_default)]
        return f"{self.name}<{r.choice(fits or (['Given'] if self.param else ['int', 'float']))}>"

    def text(self):
        above = [b for b in (self.base and self.base.name, self.is_default and "IDefaultInitializable") if b]
        lines = [f"{self.see}struct {self.name}{'' if self.param is None else f'<T{self.param}>'}{' : ' * bool(above)}{', '.join(above)}", "{"]
        for see, ty, name, value in self.fields:
            lines.append(f"    {see}{declared(ty, name)}{'' if value is None else f' = {value}'};")
        if self.is_extended:
            lines += ["}", f"extension {self.name}" if self.param is None else f"extension<T{self.param}> {self.name}<T>", "{"]
        return [*lines, *(f"    {c}" for c in self.ctors), "}"]


def declared(ty, name):
    """A declaration without a value. The lengths of an array stand behind the name."""
    ty, *lengths = re.split(r"(?=\[)", ty, maxsplit=1)
    return f"{ty} {name}{''.join(lengths)}"


def numbers(structs, ty, value):
    """An expression for each number in a value."""
    if ty in ("int", "float", "Kind"):
        return [f"int({value})"]
    if ty == "int2":
        return [f"{value}.x", f"{value}.y"]
    if ty == "Given":
        return [f"{value}.given"]
    if ty.endswith("[2]"):
        return [n for i in range(2) for n in numbers(structs, ty[:-3], f"{value}[{i}]")]
    if found := re.fullmatch(r"Tuple<int, (.*)>", ty):
        return [f"{value}._0", *numbers(structs, found[1], f"{value}._1")]
    name, _, argument = ty.partition("<")
    s = structs[name]
    out = numbers(structs, s.base.name, value) if s.base else []
    for _, ty, name, _ in s.fields:
        out += numbers(structs, re.sub(r"\bT\b", argument[:-1] or "T", ty), f"{value}.{name}")
    return out


# How a program can make a value of the type `$`: what stands outside of the function, what stands in it, the type of what is compared, and its name.
WAYS = [
    ("", "$ v;", "$", "v"),
    ("", "$ v = {};", "$", "v"),
    ("", "$ v[2] = {};", "$[2]", "v"),
    ("", "$ v[2] = { {} };", "$[2]", "v"),
    ("", "$ v[2][2] = { { {} } };", "$[2][2]", "v"),
    ("", "$ v = $();", "$", "v"),
    ("", "$ v = ($)0;", "$", "v"),
    ("", "$ v = { 1 };", "$", "v"),
    ("", "$ v = { 1, 2 };", "$", "v"),
    ("", "$ v = $(1);", "$", "v"),
    ("", "$ v = $(1.5);", "$", "v"),
    ("", "$ v = $({});", "$", "v"),
    ("static $ v;", "", "$", "v"),
    ("static $ v[2] = {};", "", "$[2]", "v"),
    ("", "static $ v;", "$", "v"),
    ("X made<X>() { X x = {}; return x; }", "$ v = made<$>();", "$", "v"),
    ("X made<X>() { X x; return x; }", "$ v = made<$>();", "$", "v"),
    ("X made<X>(int i) { X x[2] = {}; return x[i]; }", "$ v = made<$>(1);", "$", "v"),
    ("$ made<let N : int>(int i) { $ x[N] = {}; return x[i]; }", "$ v = made<2>(1);", "$", "v"),
    ("$ made() { return {}; }", "$ v = made();", "$", "v"),
    ("$ given($ v = {}) { return v; }", "$ v = given();", "$", "v"),
    ("", "Tuple<int, $> v = {};", "Tuple<int, $>", "v"),
    ("", "Tuple<int, $> v[2] = {};", "Tuple<int, $>[2]", "v"),
    ("struct Holds { int w = 4; $ v = {}; }", "Holds h;", "$", "h.v"),
    ("struct Holds { int w = 4; $ v; }", "Holds h = {};", "$", "h.v"),
    ("struct Holds { int w = 4; $ v; __init() { } }", "Holds h;", "$", "h.v"),
    ("struct Holds { int w = 4; $ v; }", "Holds h[2] = {};", "$", "h[1].v"),
    ("struct Holds { $ v; int w = 4; }", "Holds h = { {} };", "$", "h.v"),
    ("struct Holds { int w; $ v; }", "Holds h = { 1 };", "$", "h.v"),
    ("struct Below : $ { int w = 4; }", "Below v;", "$", "v"),
    ("struct Below : $ { int w = 4; }", "Below v = {};", "$", "v"),
    ("struct Below : $ { int w = 4; __init() { } }", "Below v;", "$", "v"),
    ("struct Any<X> { int w = 4; X v; }", "Any<$> h = {};", "$", "h.v"),
    ("struct Any<X> { int w = 4; X v; }", "Any<$> h[2] = {};", "$", "h[1].v"),
    ("struct Any<X> { int w = 4; X v; __init() { } }", "Any<$> h;", "$", "h.v"),
]


def program(number):
    """A program that makes one value in one way and stores all numbers in it, how many there are, and the options for it."""
    r = random.Random(number)
    known = []
    # Something that others see must not have a type that they do not see.
    see = "public " if r.random() < 0.2 else ""
    for n in range(r.randint(1, 4)):
        known.append(Struct(r, n, known, see))
    ty = known[-1].used(r, known)
    outside, inside, whole, name = (part.replace("$", ty) for part in r.choice(WAYS))
    options = ["-zero-initialize"] if r.random() < 0.25 else []
    values = numbers({s.name: s for s in known}, whole, name)
    lines = [ENUM, GIVEN, *(line for s in known for line in s.text()), outside, "RWStructuredBuffer<int> result;"]
    lines += ['[shader("compute")] [numthreads(1, 1, 1)] void test()', "{", f"    {inside}"]
    lines += [*(f"    result[{i}] = {v};" for i, v in enumerate(values[:MOST])), "}", ""]
    return "\n".join(lines), min(len(values), MOST), options


def run(*command):
    """Whether a compiler does its work, and what it says."""
    try:
        done = subprocess.run([str(c) for c in command], capture_output=True, text=True, errors="replace", stdin=subprocess.DEVNULL, timeout=60)
    except subprocess.TimeoutExpired:
        return False, "it takes too long"
    return done.returncode == 0, done.stdout + done.stderr


def error_of(said):
    """The first error, or `None` when the compiler has broken off."""
    found = re.search(r"(?m)^(?:fatal )?error.*", said)
    return found and found[0]


def compare(args, folder, number):
    """What kind of answer the compilers give to one program, in capitals if it is wrong, and a note about it."""
    source, hlsl, plan = (folder / f"{number}.{ending}" for ending in ("slang", "hlsl", "txt"))
    text, count, options = program(number)
    source.write_text(text)

    def values(path, name, *options):
        plan.write_text(f"slag-job 1\nentry test\ndispatch 1 1 1\nbuffer {name} 4 {count} - - out {' '.join(['0'] * count)}\n")
        is_fine, said = run(args.slagc, path, "-entry", "test", "-stage", "compute", *options, "-run", plan)
        found = re.search(r"(?m)^output .*", said)
        return (found[0].split()[3:], said) if is_fine and found else (None, said)

    ours, said = values(source, "result", *options)
    is_fine, heard = run(args.slangc, source, "-target", "hlsl", "-entry", "test", "-stage", "compute", *options, "-line-directive-mode", "none", "-o", hlsl)
    if not is_fine:
        why = error_of(heard)
        return number, "upstream breaks off" if not why else "only slag accepts it" if ours else "both refuse", why
    theirs, unread = values(hlsl, "result_0")
    if not ours:
        # Upstream also accepts some structs that it cannot make, and warns that it leaves a field alone.
        is_left = UNMADE in heard and theirs and set(theirs) & set(UNSET)
        return number, "upstream accepts it, but leaves a field unset" if is_left else "ONLY UPSTREAM", error_of(said) or "slag breaks off"
    if not theirs:
        dxc = os.environ.get("SLAG_DXC")
        is_code = not dxc or run(dxc, "-T", "cs_6_6", "-E", "test", hlsl)[0]
        return number, "UPSTREAM'S CODE CANNOT RUN" if is_code else "upstream's code is wrong", error_of(unread)
    # Nobody can rely on a value that upstream leaves undefined.
    if any(a != b and a not in UNSET for a, b in zip(theirs, ours)):
        return number, "OTHER VALUES", f"{' '.join(theirs)} | {' '.join(ours)}"
    return number, "upstream leaves a part unset" if set(theirs) & set(UNSET) else "the same", ""


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--slagc", default=ROOT / "target/release/slagc")
    parser.add_argument("--slangc", default=os.environ.get("SLANG_BIN") and pathlib.Path(os.environ["SLANG_BIN"]) / "slangc")
    parser.add_argument("--programs", type=int, default=400)
    parser.add_argument("--first", type=int, default=0, help="the number of the first program")
    parser.add_argument("--keep", type=pathlib.Path, help="where to leave all files")
    args = parser.parse_args()
    if not args.slangc:
        parser.error("neither --slangc nor SLANG_BIN says where upstream's compiler is")
    with tempfile.TemporaryDirectory() as temporary, concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:
        folder = args.keep or pathlib.Path(temporary)
        folder.mkdir(parents=True, exist_ok=True)
        rows = list(pool.map(lambda n: compare(args, folder, n), range(args.first, args.first + args.programs)))
    for kind, count in sorted(collections.Counter(kind for _, kind, _ in rows).items()):
        print(f"{count:5} {kind}")
    wrong = [row for row in rows if row[1].isupper()]
    for number, kind, note in wrong[:10]:
        print(f"    error: program {number}: {kind.lower()}: {note}")
    sys.exit(bool(wrong))


if __name__ == "__main__":
    main()
