"""Makes programs of parts of real ones, and compares whether slag and upstream accept them.

    python3 tools/mixed.py [--slagc <path>] [--slangc <path>] [--programs <number>] [--first <number>] [--keep <folder>]
    python3 tools/mixed.py --fetch

Somebody has thought of what a test holds, and real programs hold few mistakes.
So this tool takes a program that slag accepts, and changes it at one to three places: another expression, type, statement, modifier or declaration, mostly from the same program.
Whatever comes out, slag has to end by itself, and it has to accept what upstream accepts.
Upstream finds some mistakes only when it writes code, and some never. So it does not count as accepted if the code for SPIR-V or DXIL is refused, by upstream or by a validator, and that of the real program is not.
Nobody accepts most of these programs. So a number stands for some of them, up to the first one that a compiler accepts.

The real programs are upstream's tests in the folder SLANG_SOURCE, and all that lies in the folder MIXED_SOURCES if it is there.
With `--fetch`, this folder gets the tests of DXC, which hold all of HLSL, and the collections of `tools/shader_collections.py`.
A number stands for the same programs on every machine with the same sources.
Upstream's compiler is the one in the folder SLANG_BIN if no other is given.
The validators are SLAG_SPIRV_VAL and SLAG_DXC. Without them, upstream alone says whether its code is right.
What takes programs apart has to be beside slagc: `cargo build -p slag-syntax --example parts`.
`--keep` leaves each program there, and what is different from the real one.
The exit code is 1 when slag refuses what upstream accepts, or does not end by itself.
"""

import argparse
import bisect
import collections
import concurrent.futures
import dataclasses
import difflib
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile

import shader_collections
from dice import Dice

ROOT = pathlib.Path(__file__).resolve().parent.parent
HLSL = {"repository": "github.com/microsoft/DirectXShaderCompiler", "revision": "9c9779de3d7a60f9ff6bf7e3fdc566dd32de8956"}
# How many programs a number stands for at most, and how long a compiler may take for one, in seconds.
TRIES = 6
LONGEST = 60
# Programs with more bytes than this are not put behind another one.
SHORT = 4000

VALUES = [
    *("0", "1", "2u", "-1", "1.5", "2.0h", "true", "false", "3000000000", "0x80000000", "-2147483648", "1ll", "1ull", "0.0", "1e30"),
    *("float3(1, 2, 3)", "int2(1, 2)", "half4(0)", "bool3(true)", "uint64_t(5)", "(int8_t)3", "float2x2(1, 0, 0, 1)", "uint2(1)"),
    *("{}", "{ 1, 2 }", "nullptr", "none", '"text"', "float4(0).xyz", "int3(1, 2, 3).zx", "'a'", "float3x3(0)", "double(1)", "1.0l"),
    *("uint16_t(7)", "int16_t2(1, 2)", "float16_t(1)", "min16float(1)", "makeTuple(1, 2.0)", "(float[2]){ 1, 2 }", "sizeof(int)"),
]
TYPES = [
    *("int", "uint", "float", "half", "double", "bool", "int8_t", "uint8_t", "int16_t", "uint16_t", "int64_t", "uint64_t", "void"),
    *("float2", "float3", "float4", "int2", "int3", "uint2", "uint4", "half3", "bool2", "bool3", "float3x3", "float4x4", "int2x2"),
    *("float[2]", "int[3]", "int[]", "float2[2][3]", "Optional<int>", "Optional<float3>", "Tuple<int, float>", "int*", "float3*"),
    *("StructuredBuffer<float>", "RWStructuredBuffer<int>", "ByteAddressBuffer", "Texture2D", "Texture2D<float4>", "SamplerState"),
    *("ConstantBuffer<int>", "vector<float, 3>", "vector<int, 1>", "matrix<float, 2, 3>", "Atomic<int>", "String", "NativeString"),
    *("IArithmetic", "IInteger", "IFloat", "IDifferentiable", "IComparable", "This", "DescriptorHandle<Texture2D>", "Ptr<int>"),
    *("float1", "int1x1", "size_t", "intptr_t", "min16int", "ParameterBlock<int>", "RWTexture2D<float>", "Array<int, 2>"),
]
AROUND_TYPES = [
    *("{}[2]", "{}*", "{}[]", "const {}", "some {}", "dyn {}", "Optional<{}>", "vector<{}, 3>", "matrix<{}, 2, 2>", "Tuple<{}, int>"),
    *("StructuredBuffer<{}>", "Array<{}, 2>", "DifferentialPair<{}>", "Ptr<{}>", "functype({}) -> int"),
]
OPERATORS = {
    "unary": ["-", "+", "!", "~", "*", "&", "++", "--"],
    "binary": ["+", "-", "*", "/", "%", "&", "|", "^", "&&", "||", "==", "!=", "<", ">", "<=", ">=", "<<", ">>", ","],
    "assign": ["=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>="],
}
AROUND_EXPRESSIONS = [
    *("(int)({})", "(float)({})", "(uint)({})", "(bool)({})", "(half)({})", "(int64_t)({})", "(double)({})", "(uint8_t)({})", "((float3){})"),
    *("float3({})", "int2({}, {})", "bool({})", "int({})", "vector<float, 2>({})", "float2x2({}, {})", "Optional<int>({})", "{{ {} }}"),
    *("-({})", "!({})", "~({})", "&({})", "*({})", "({})++", "({}).x", "({}).xy", "({})[0]", "{} /* */", "no_diff({})", "(() => {})()"),
    *("({}, {})", "({} + {})", "({} == {})", "({} && {})", "({} < {})", "({} << 1)", "({} * 2.0)", "(1u - {})", "({} % 3)", "({} | 1)"),
    *("(true ? {} : {})", "({} ? 1 : 2)", "({} is int)", "({} as float)", "makeOptional({})", "makeTuple({}, {})"),
]
CALLS = [
    *("abs", "min", "max", "dot", "length", "asuint", "asfloat", "asint", "any", "all", "select", "lerp", "clamp", "mul", "transpose"),
    *("countbits", "saturate", "normalize", "cross", "detach", "sqrt", "floor", "step", "sign", "isnan", "firstbithigh", "reversebits"),
    *("fmod", "InterlockedAdd", "sizeof", "alignof", "countof", "fwd_diff", "bwd_diff", "bit_cast<int>", "reinterpret<uint>", "diffPair"),
    "printf",
]
MEMBERS = [
    *("x", "xy", "xyz", "xx", "w", "rgb", "_m00", "_11", "_0", "_1", "p", "d", "value", "hasValue", "dzero", "Length", "getCount"),
    *("Load", "Sample"),
]
WORDS = [
    *("static", "const", "static const", "constexpr", "inout", "out", "in", "ref", "__constref", "[__constref]", "public", "private"),
    *("internal", "extern", "export", "override", "inline", "dyn", "param", "uniform", "groupshared", "no_diff", "precise", "volatile"),
    *("globallycoherent", "nointerpolation", "row_major", "unorm", "[mutating]", "[nonmutating]", "[Differentiable]", "[NoSideEffect]"),
    *("[ForceInline]", "[numthreads(1, 1, 1)]", '[shader("compute")]', "[unroll]", "[Flags]", "[sealed]", "[open]"),
    *("[anyValueSize(16)]", '[deprecated("x")]', '[KnownBuiltin("x")]'),
]
JUMPS = ["break;", "continue;", "return;", "return 0;", "discard;", ";", "{ }"]
AROUND_STATEMENTS = [
    *("{{ {} }}", "if (true) {{ {} }}", "if (1 < 2) {{ {} }} else {{ {} }}", "if (let v_ = Optional<int>(1)) {{ {} }}", "defer {{ {} }}"),
    *("for (int i_ = 0; i_ < 2; i_++) {{ {} }}", "[unroll] for (int i_ = 0; i_ < 2; i_++) {{ {} }}"),
    *("[ForceUnroll] for (int i_ = 0; i_ < 2; ++i_) {{ {} }}", "outer_: for (;;) {{ {} break outer_; }}"),
    *("while (true) {{ {} break; }}", "do {{ {} }} while (false);", "switch (1) {{ case 0: {} break; default: break; }}"),
    *("switch (2) {{ case 0: case 2: {} default: break; }}", "__target_switch {{ case spirv: {} default: {} }}"),
]
GENERICS = ["<T>", "<T : {}>", "<T : {} = int>", "<T = float>", "<T, U : {}>", "<each T>", "<let N : int>", "<int N>"]
AROUND_DECLARATIONS = [
    *("namespace Q_ {{ {} }}", "namespace Q_ {{ {} }}\nusing namespace Q_;", "struct Q_ {{ {} }}", "interface Q_ {{ {} }}"),
    *("extension int {{ {} }}", "__generic<T_> extension T_ {{ {} }}"),
]
NAME = re.compile(r"[A-Za-z_]\w*")
# The stages by the names that DXC has for them, and by the endings of files that hold one shader each.
PROFILES = {"vs": "vertex", "ps": "fragment", "cs": "compute", "gs": "geometry", "hs": "hull", "ds": "domain", "ms": "mesh", "as": "amplification"}
ENDINGS = {
    **{"vert": "vertex", "frag": "fragment", "comp": "compute", "geom": "geometry", "tesc": "hull", "tese": "domain", "mesh": "mesh"},
    **{"task": "amplification", "rgen": "raygeneration", "rchit": "closesthit", "rmiss": "miss", "rahit": "anyhit", "rint": "intersection"},
}


@dataclasses.dataclass(frozen=True)
class Part:
    """A piece of a program. `crates/slag-syntax/examples/parts.rs` says what the letters and the words are."""

    start: int
    end: int
    # The function around it, or -1.
    body: int
    word: str


class Missing(Exception):
    """A program has no part like the one that a change needs."""


class Source:
    """A program with its parts, by their letters. A character stands for a byte, so that the places fit."""

    def __init__(self, path, text, parts):
        self.path, self.text, self.parts = path, text, parts

    @staticmethod
    def read(line):
        path, *parts = line.split("\t")
        found = collections.defaultdict(list)
        for letter, start, end, body, word in (p.split(" ", 4) for p in parts):
            found[letter].append(Part(int(start), int(end), int(body), word))
        return Source(path, pathlib.Path(path).read_bytes().decode("latin-1"), found)

    def with_other(self, other):
        """Both programs in one. What both declare gets another name in the second."""
        names = lambda s: {p.word.split(":", 1)[1] for p in s.parts["d"] if p.body < 0}
        both = {n for n in names(self) & names(other) if NAME.fullmatch(n)}
        ends = [m.end() for m in NAME.finditer(other.text) if m[0] in both]
        text = NAME.sub(lambda m: m[0] + "_b" if m[0] in both else m[0], other.text)
        moved = lambda at: len(self.text) + 1 + at + 2 * bisect.bisect_right(ends, at)
        bodies = 1 + max((p.body for some in self.parts.values() for p in some), default=-1)
        parts = collections.defaultdict(list, {letter: list(some) for letter, some in self.parts.items()})
        for letter, some in other.parts.items():
            parts[letter] += [Part(moved(p.start), moved(p.end), p.body + bodies if p.body >= 0 else -1, p.word) for p in some]
        return Source(self.path, f"{self.text}\n{text}", parts)

    def some(self, r, letters, near=None):
        """A part with one of the letters, mostly from the same function as another part."""
        parts = self.parts[r.choice(letters)]
        if near and near.body >= 0 and r.random() < 0.75:
            parts = [p for p in parts if p.body == near.body] or parts
        if not parts:
            raise Missing
        return r.choice(parts)

    def outer(self, r):
        """A declaration that is in no function."""
        found = [p for p in self.parts["d"] if p.body < 0]
        if not found:
            raise Missing
        return r.choice(found)

    def names(self, *kinds):
        found = (p.word.split(":", 1) for p in self.parts["n"])
        return [name for kind, name in found if not kinds or kind in kinds]

    def cut(self, part):
        return self.text[part.start : part.end]


# Every way to change a program is here as often as it is chosen among a hundred times.
EDITS = []


def edit(weight):
    """Makes a function a way to change a program. It gets the dice and the program, and gives where something else stands, and what."""

    def add(function):
        EDITS.extend([function] * weight)
        return function

    return add


@edit(12)
def another_expression(r, s):
    one = s.some(r, "e")
    return one.start, one.end, s.cut(s.some(r, "e", one))


@edit(6)
def a_value(r, s):
    one = s.some(r, "e")
    return one.start, one.end, r.choice(VALUES)


@edit(9)
def around_an_expression(r, s):
    one = s.some(r, "e")
    form = r.choice(AROUND_EXPRESSIONS)
    others = [s.cut(s.some(r, "e", one)) for _ in range(form.count("{}") - 1)]
    return one.start, one.end, form.format(s.cut(one), *others)


@edit(4)
def a_call(r, s):
    one, own = s.some(r, "e"), s.names("Func")
    name = r.choice(own if own and r.random() < 0.4 else CALLS)
    args = [one, *(s.some(r, "e", one) for _ in range(r.randrange(3)))]
    return one.start, one.end, f"{name}({', '.join(map(s.cut, args))})"


@edit(5)
def another_operator(r, s):
    one = s.some(r, "o")
    return one.start, one.end, f" {r.choice(OPERATORS[one.word])} "


@edit(5)
def another_member(r, s):
    one, own = s.some(r, "m"), s.names()
    return one.start, one.end, r.choice(own if own and r.random() < 0.6 else MEMBERS)


@edit(4)
def more_or_fewer_arguments(r, s):
    one = s.some(r, "r")
    if r.random() < 0.5:
        return one.end, one.end, f", {s.cut(s.some(r, 'e', one))}"
    number, count = map(int, one.word.split("/"))
    comma = s.text.find(",", one.end) if number + 1 < count else -1
    return one.start, one.end if comma < 0 else comma + 1, ""


@edit(8)
def another_type(r, s):
    one = s.some(r, "tta")
    return one.start, one.end, s.cut(s.some(r, "t"))


@edit(5)
def a_usual_type(r, s):
    one = s.some(r, "tta")
    return one.start, one.end, r.choice(TYPES)


@edit(4)
def around_a_type(r, s):
    one = s.some(r, "tta")
    return one.start, one.end, r.choice(AROUND_TYPES).format(s.cut(one))


@edit(3)
def no_statement(r, s):
    one = s.some(r, "s")
    if one.word == "block":
        raise Missing
    return one.start, one.end, ";"


@edit(4)
def one_more_statement(r, s):
    one = s.some(r, "s")
    return one.start, one.start, s.cut(s.some(r, "s", one)) + "\n"


@edit(4)
def around_a_statement(r, s):
    one = s.some(r, "s")
    form = r.choice(AROUND_STATEMENTS)
    return one.start, one.end, form.format(*[s.cut(one)] * 2)


@edit(2)
def a_jump(r, s):
    one = s.some(r, "s")
    return one.start, one.start, r.choice(JUMPS) + "\n"


@edit(2)
def no_declaration(r, s):
    one = s.outer(r)
    return one.start, one.end, ""


@edit(4)
def a_declaration_elsewhere(r, s):
    one = s.outer(r)
    return one.start, one.start, s.cut(s.outer(r)) + "\n"


@edit(2)
def around_a_declaration(r, s):
    one = s.outer(r)
    return one.start, one.end, r.choice(AROUND_DECLARATIONS).format(s.cut(one))


@edit(3)
def another_modifier(r, s):
    one = s.some(r, "w")
    return one.start, one.end, r.choice(WORDS) if r.random() < 0.5 else ""


@edit(5)
def one_more_modifier(r, s):
    one = s.some(r, "ddp")
    return one.start, one.start, r.choice(WORDS) + " "


@edit(2)
def another_name(r, s):
    one = s.some(r, "n")
    return one.start, one.end, s.cut(s.some(r, "n", one))


@edit(3)
def another_parameter(r, s):
    one, way = s.some(r, "p"), r.randrange(4)
    if way == 0:
        return one.end, one.end, f", {s.cut(s.some(r, 'p'))}"
    if way == 1:
        return one.end, one.end, f" = {r.choice(VALUES)}"
    if way == 2:
        return one.start, one.end, s.cut(s.some(r, "p"))
    comma, close = (s.text.find(c, one.end) for c in ",)")
    return one.start, comma + 1 if 0 < comma < close else one.end, ""


@edit(3)
def generic_parameters(r, s):
    kinds = ("Func", "Struct", "Interface", "Subscript", "Ctor", "TypeAlias", "Extension")
    fitting = [p for p in s.parts["n"] if p.word.split(":")[0] in kinds]
    if not fitting:
        raise Missing
    one = r.choice(fitting)
    bounds = [*s.names("Interface"), "IFloat", "IInteger", "IDifferentiable", "__BuiltinArithmeticType"]
    return one.end, one.end, r.choice(GENERICS).format(r.choice(bounds))


@edit(1)
def no_constraint(r, s):
    one = s.some(r, "hg")
    return one.start, one.end, ""


class Mixer:
    """Makes programs. `is_right` says whether a source can be a start."""

    def __init__(self, sources, is_right):
        self.sources, self.is_right, self.known = sources, is_right, {}

    def source(self, r):
        while True:
            one = r.choice(self.sources)
            # Threads that ask at the same time get the same answer.
            if one.path not in self.known:
                self.known[one.path] = self.is_right(one)
            if self.known[one.path]:
                return one

    def programs(self, number):
        """The programs of a number: each as the source that it comes from and its text."""
        r = Dice(number)
        while True:
            source = self.source(r)
            if r.random() < 0.25:
                other = self.source(r)
                if other is not source and len(other.text) < SHORT:
                    source = source.with_other(other)
            yield source, changed(r, source)


def changed(r, source):
    edits, count = [], 1 if r.random() < 0.7 else r.randint(2, 3)
    # Some programs have few parts, or only parts that lie in each other.
    for _ in range(40):
        try:
            start, end, new = r.choice(EDITS)(r, source)
        except Missing:
            continue
        if all(end <= s or start >= e for s, e, _ in edits):
            edits.append((start, end, new))
        if len(edits) == count:
            break
    return replaced(source.text, edits)


def replaced(text, edits):
    """A text with something else at some places: where each starts and ends, and what stands there."""
    for start, end, new in sorted(edits, reverse=True):
        text = text[:start] + new + text[end:]
    return text


def apart(slagc, files):
    """The programs in these files, as far as their texts show what the parser reads."""
    program = pathlib.Path(slagc).resolve().parent / "examples/parts"
    if not program.exists():
        sys.exit(f"there is no {program}. `cargo build -p slag-syntax --example parts` makes it")
    paths = "".join(f"{f}\n" for f in files).encode()
    done = subprocess.run([str(program)], input=paths, stdout=subprocess.PIPE, check=True)
    return [Source.read(line) for line in done.stdout.decode("latin-1").splitlines()]


def ask(*command, seconds=LONGEST):
    """How a compiler ends: that it accepts or refuses a program, or something that it should not do. And what it says."""
    try:
        done = subprocess.run([str(w) for w in command], capture_output=True, stdin=subprocess.DEVNULL, timeout=seconds)
    except subprocess.TimeoutExpired:
        return "does not end", ""
    said = (done.stderr + done.stdout).decode("latin-1")
    if "error[S0002]" in said:
        return "finds a mistake of its own", said
    # A signal gives a negative number, and a panic 101. Upstream refuses with 255 or 1, and slagc with 2, or 77 for what it does not support.
    is_broken = done.returncode < 0 or done.returncode == 101
    return f"breaks off with {done.returncode}" if is_broken else "refuses" if done.returncode else "accepts", said


def first_error(said):
    """The first error without the names in it, so that the same mistake in two programs reads the same."""
    found = re.search(r"(?m)^(?:fatal |internal )?error(?:\[(\w+)\])?: (.*)", said)
    if not found:
        return "nothing"
    return f"{found[1] or ''}: " + re.sub(r"'[^']*'", "'…'", found[2])


def kept(folder, number, source, text):
    """Writes a program, and gives its place. `folder` is for all files, or only for a while."""
    path = folder / f"{number}.slang"
    path.write_bytes(text.encode("latin-1"))
    lines = difflib.unified_diff(source.text.splitlines(), text.splitlines(), source.path, path.name, lineterm="")
    (folder / f"{number}.diff").write_text("\n".join(lines) + "\n", encoding="utf-8")
    return path


def entry_points(path, text):
    """The functions that a program starts with, each with its stage, as far as the program, the words for its test or the name of its file tell."""
    found = {}

    def behind(attribute):
        for at in re.finditer(attribute, text):
            rest = re.sub(r"^(?:\s*(?:\[[^\]]*\]|//.*\n))+", "", text[at.end() :])
            if name := re.search(r"(\w+)\s*(?:<[^({;]*>)?\s*\(", rest):
                yield name[1], at

    for name, at in behind(r'\[\s*shader\s*\(\s*"(\w+)"\s*\)\s*\]'):
        found.setdefault(name, at[1])
    if found:
        return found
    for line in re.findall(r"//\s*(?:TEST|RUN).*", text):
        words = dict(re.findall(r"[-/](entry|stage|T|E)\s*(\w+)", line))
        if words.get("T", "")[:2] in PROFILES:
            found.setdefault(words.get("E", "main"), PROFILES[words["T"][:2]])
        elif "entry" in words and "stage" in words:
            found.setdefault(words["entry"], words["stage"])
        elif "COMPARE_COMPUTE" in line:
            found.setdefault("computeMain", "compute")
    found = {name: stage for name, stage in found.items() if re.search(rf"\b{name}\b\s*[(<]", text)}
    if found:
        return found
    if groups := {name: "compute" for name, _ in behind(r"\[\s*numthreads\b[^\]]*\]")}:
        return groups
    main = re.search(r"\b(\w*[mM]ain\w*)\s*\(", text)
    ending = next((ENDINGS[p] for p in pathlib.Path(path).name.split(".") if p in ENDINGS), None)
    by_result = "fragment" if re.search("SV_TARGET", text, re.I) else "vertex" if re.search("SV_POSITION", text, re.I) else None
    return {main[1]: ending or by_result} if main and (ending or by_result) else {}


def makes_code(slangc, path, near, starts, target):
    """Whether upstream makes code of a program for all its entry points, and a validator accepts it."""
    for entry, stage in starts.items():
        out = path.with_name(f"{path.name}.{entry}.{target}")
        out.unlink(missing_ok=True)
        how, _ = ask(slangc, path, "-I", near, "-target", target, "-entry", entry, "-stage", stage, "-o", out)
        if how != "accepts" or not out.exists():
            return False
        profile = next((p for p, s in PROFILES.items() if s == stage), "lib")
        spirv_val, dxc = os.environ.get("SLAG_SPIRV_VAL"), os.environ.get("SLAG_DXC")
        checks = {
            "spirv": spirv_val and [spirv_val, "--target-env", "vulkan1.4", "--scalar-block-layout", "--allow-localsizeid", out],
            "hlsl": dxc and [dxc, "-T", f"{profile}_6_6", "-E", entry, "-enable-16bit-types", "-Fo", os.devnull, out],
        }
        if checks[target] and ask(*checks[target])[0] != "accepts":
            return False
    return True


def has_code(slangc, path, source, text):
    """Whether upstream makes valid code of a program. None if it makes none of the real one either, so that nothing shows it."""
    near = pathlib.Path(source.path).parent
    before = path.with_name(f"{path.stem}.before.slang")
    before.write_bytes(source.text.encode("latin-1"))
    starts, old = entry_points(source.path, text), entry_points(source.path, source.text)
    if starts and old:
        for target in ("spirv", "hlsl"):
            if makes_code(slangc, path, near, starts, target):
                return True
            if makes_code(slangc, before, near, old, target):
                return False
    return None


def compare(args, mixer, folder, number):
    """What kind of answer the compilers give to the programs of a number, in capitals if it is wrong, and a note about it."""
    for (source, text), _ in zip(mixer.programs(number), range(TRIES)):
        path = kept(folder, number, source, text)
        # Modules are looked for beside the real program.
        words = [path, "-I", pathlib.Path(source.path).parent, "-no-codegen"]
        ours, said = ask(args.slagc, *words)
        if ours not in ("accepts", "refuses"):
            return number, f"SLAG {ours.upper()}", first_error(said)
        theirs, told = ask(args.slangc, *words)
        if theirs not in ("accepts", "refuses"):
            return number, f"upstream {theirs}", ""
        if ours == theirs == "accepts":
            return number, "both accept one", ""
        if theirs == "accepts":
            good = has_code(args.slangc, path, source, text)
            if good is False:
                return number, "upstream accepts one, but makes no valid code of it", ""
            return number, "ONLY SLAG REFUSES IT" + ("" if good else ", AND NOTHING SHOWS WHETHER ITS CODE IS VALID"), first_error(said)
        if ours == "accepts":
            return number, f"only upstream refuses it: {first_error(told).split(':')[0]}", ""
    return number, "both refuse all", ""


def report(rows):
    """Shows how often there was each answer, and what is wrong. Gives the exit code."""
    for kind, count in collections.Counter(kind for _, kind, _ in rows).most_common():
        print(f"{count:6} {kind.lower() if kind.isupper() else kind}")
    wrong = [row for row in rows if row[1].isupper()]
    for number, kind, note in wrong:
        # Only the first line says what is wrong. The others show it.
        print(f"error: program {number}: {kind.lower()}: {note}".replace("\n", "\n    "))
    return bool(wrong)


def options(what):
    """The options that the tools for mixed programs have in common."""
    parser = argparse.ArgumentParser(description=what, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--slagc", default=ROOT / "target/debug/slagc", type=pathlib.Path)
    parser.add_argument("--slangc", default=os.environ.get("SLANG_BIN") and pathlib.Path(os.environ["SLANG_BIN"]) / "slangc")
    parser.add_argument("--programs", type=int, default=2000)
    parser.add_argument("--first", type=int, default=0, help="the number of the first program")
    parser.add_argument("--jobs", type=int, default=os.cpu_count())
    parser.add_argument("--keep", type=pathlib.Path, help="where to leave all files")
    return parser


def work(args, function):
    """Calls a function with a folder and each number, and reports what comes out."""
    with tempfile.TemporaryDirectory() as temporary, concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        folder = args.keep or pathlib.Path(temporary)
        folder.mkdir(parents=True, exist_ok=True)

        def row(number):
            number, kind, note = function(folder, number)
            if kind.isupper():
                note += "\n" + (folder / f"{number}.diff").read_text(encoding="utf-8").rstrip()
            return number, kind, note

        return report(list(pool.map(row, range(args.first, args.first + args.programs))))


def main():
    parser = options(__doc__)
    parser.add_argument("--fetch", action="store_true", help="get the programs for MIXED_SOURCES, and stop")
    args = parser.parse_args()
    more = os.environ.get("MIXED_SOURCES")
    if args.fetch:
        if not more:
            parser.error("MIXED_SOURCES has to name the folder")
        shader_collections.fetch(HLSL, pathlib.Path(more), "tools/clang/test")
        for file in sorted(shader_collections.FOLDER.glob("*.json")):
            shader_collections.fetch(json.loads(file.read_text()), pathlib.Path(more))
        return 0
    if not args.slangc or "SLANG_SOURCE" not in os.environ:
        parser.error("SLANG_BIN and SLANG_SOURCE have to say where upstream's compiler and its tests are")
    # The order must not depend on where the folders are.
    folders = [pathlib.Path(os.environ["SLANG_SOURCE"]) / "tests", *([pathlib.Path(more)] if more else [])]
    files = [f for top in folders for f in sorted(top.rglob("*"), key=lambda f: f.relative_to(top).parts) if f.suffix in (".slang", ".hlsl")]
    mixer = Mixer(apart(args.slagc, files), lambda s: ask(args.slagc, s.path, "-no-codegen")[0] == "accepts")
    return work(args, lambda folder, number: compare(args, mixer, folder, number))


if __name__ == "__main__":
    sys.exit(main())
