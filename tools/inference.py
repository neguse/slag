"""Compares which types generic parameters become, and which of several functions a call means, with upstream.

    python3 tools/inference.py [--slagc <path>] [--slangc <path>] [--programs <number>] [--first <number>] [--keep <folder>]

A wrong choice stops nothing: the program computes with another type or calls another function, and nobody is told.
Each program has functions with constraints that are made at random, some of them with the same name, and calls with numbers of different types.
What a call gives says which function has run, what its parameters have become, and which of its optional constraints are fulfilled.
Slag's interpreter runs both the program and the HLSL that upstream makes of it.
A call that a compiler refuses is taken out for that compiler, and the number of the message is the answer.
A number stands for one program, which is the same on every machine.
Upstream's compiler is the one in the folder SLANG_BIN if no other is given.
The exit code is 1 when an answer differs.
"""

import argparse
import collections
import concurrent.futures
import os
import pathlib
import re
import subprocess
import sys
import tempfile

from dice import Dice

ROOT = pathlib.Path(__file__).resolve().parent.parent

# The types of numbers. The place of a type in this list stands for it in an answer.
TYPES = ["bool", "int16_t", "int", "int64_t", "uint16_t", "uint", "uint64_t", "half", "float", "double"]
# Interfaces of the program, and the types that conform to them. The gaps between these make a type change more than once.
OWN = {
    "IA": ["int", "uint", "float"],
    "IB": ["float", "double", "half"],
    "IC": ["uint", "uint64_t", "int64_t"],
    "ID": ["int", "float", "bool"],
    "IE": ["int64_t", "double"],
    "IF": ["uint"],
    "IG": ["half", "int16_t", "uint16_t"],
    "IH": ["bool", "uint", "double"],
}
# Interfaces of the library that some of the types conform to.
LIBRARY = [
    *("__BuiltinType", "__BuiltinArithmeticType", "__BuiltinSignedArithmeticType", "__BuiltinIntegerType"),
    *("__BuiltinFloatingPointType", "__BuiltinLogicalType", "IArithmetic", "IInteger", "IFloat", "IComparable", "IRangedValue"),
]
LITERALS = ["1", "-3", "1u", "7ll", "1.5", "1.5h", "2.5f", "true"]
# What a function takes, and whether each argument is a number, a vector or an array.
SHAPES = [
    *(("T a", "n"), ("T a, T b", "nn"), ("T a, T b, T c", "nnn"), ("T a[2]", "a")),
    *(("vector<T, 2> a", "v"), ("vector<T, 2> a, T b", "vn"), ("T a, vector<T, 2> b", "nv")),
    *(("T a, U b", "nn"), ("T a, U b, T c", "nnn"), ("vector<T, 2> a, U b", "vn")),
]
CALLS = 8


def constraints(r, param):
    """What stands in the angle brackets for a parameter, what stands behind the function, and which interfaces are optional."""
    asked = r.shuffled(r.sample(OWN, r.choice([0, 1, 1, 2, 2, 3])) + r.sample(LIBRARY, r.choice([0, 1, 1, 2])))
    optional = [i for i in asked if r.random() < 0.15]
    # Every number has a name, so this one changes nothing but the order.
    asked.insert(r.choice([0, len(asked)]), "IName")
    needed = [i for i in asked if i not in optional]
    behind = [f"where optional {param} : {i}" if i in optional else f"where {param} : {i}" for i in asked]
    if r.random() < 0.5:
        return f"{param} : {' & '.join(needed)}", [w for w in behind if "optional" in w], optional
    return param, behind, optional


def function(r, name, answer, params, is_generic):
    """A function that gives the answer and what is known about its own parameters."""
    if not is_generic:
        params = params.replace("T", r.choice(TYPES)).replace("U", r.choice(TYPES))
        return f"int {name}({params}) {{ return {answer}; }}"
    inside, behind, answer = [], [], [answer]
    for k, param in enumerate("TU" if "U" in params else "T"):
        first, later, optional = constraints(r, param)
        inside.append(first)
        behind += later
        answer.append(f"{10**k} * {param}.name()")
        answer += [f"({param} is {i} ? {100 * 2 ** (4 * k + j)} : 0)" for j, i in enumerate(optional[:4])]
    return f"int {name}<{', '.join(inside)}>({params}) {' '.join(r.shuffled(behind))} {{ return {' + '.join(answer)}; }}"


def program(number):
    """The lines of a program, the number of the first line with a call, and the calls."""
    r = Dice(number)
    lines = ["RWStructuredBuffer<int> result;", "StructuredBuffer<int> given;", "interface IName { static int name(); }"]
    lines += [f"extension {t} : IName {{ static int name() {{ return {k}; }} }}" for k, t in enumerate(TYPES)]
    for interface, types in OWN.items():
        lines += [f"interface {interface} {{ }}", *(f"extension {t} : {interface} {{ }}" for t in types)]
    calls = []
    for f in range(5):
        params, kinds = r.choice(SHAPES)
        # Some belong to a struct with a parameter of its own.
        owner = r.choice(TYPES) if r.random() < 0.3 else None
        known = {}
        for n in range(r.choice([1, 1, 2, 3])):
            answer = f"{n * 1000000}" + " + 100000 * W.name()" * bool(owner)
            text = function(r, f"f{f}", answer, params, r.random() < 0.7)
            # Two that ask for the same are one function with two bodies, in whatever order they say it.
            words = re.findall(r"\w+", text.split("{")[0])
            known.setdefault(frozenset(words) - {"where"} if "<T" in text else tuple(words), text)
        lines += [f"struct S{f}<W : IName>", "{", *(f"    static {text}" for text in known.values()), "}"] if owner else known.values()
        for _ in range(CALLS):
            args = [r.choice(LITERALS) if k == "n" and r.random() < 0.2 else f"{k}_{r.choice(TYPES)}" for k in kinds]
            calls.append(f"S{f}<{owner}>." * bool(owner) + f"f{f}({', '.join(args)})")
    lines += ['[shader("compute")] [numthreads(1, 1, 1)]', "void test()", "{"]
    lines += [f"    {t} n_{t} = {t}(given[0]); vector<{t}, 2> v_{t} = n_{t}; {t} a_{t}[2] = {{ n_{t}, n_{t} }};" for t in TYPES]
    first = len(lines) + 1
    lines += [f"    result[{k}] = {c};" for k, c in enumerate(calls)]
    # Upstream drops the buffer when nobody reads it.
    return [*lines, f"    result[{len(calls)}] = given[0];", "}"], first, calls


def run(*command):
    """Whether a compiler does its work, and what it says."""
    try:
        done = subprocess.run([str(c) for c in command], capture_output=True, text=True, errors="replace", stdin=subprocess.DEVNULL, timeout=60)
    except subprocess.TimeoutExpired:
        return False, "it takes too long"
    return done.returncode == 0, done.stdout + done.stderr


def answers(compiler, slagc, source, lines, first, count):
    """The answers to all calls by one compiler, or none and what it says."""
    lines, refused = list(lines), {}
    hlsl, plan = source.with_suffix(".hlsl"), source.with_suffix(".txt")
    while True:
        source.write_text("\n".join(lines) + "\n")
        is_fine, said = run(compiler, source, "-target", "hlsl", "-entry", "test", "-stage", "compute", "-line-directive-mode", "none", "-o", hlsl)
        if is_fine:
            break
        found = {int(line) - first: code for code, line in re.findall(r"error\[(\w+)\].*\n\s*-+> .*?:(\d+):\d+", said)}
        found = {k: code for k, code in found.items() if 0 <= k < count and k not in refused}
        if not found:
            return None, said
        refused.update(found)
        for k in found:
            lines[first + k - 1] = ""
    path, names = (source, ("given", "result")) if compiler == slagc else (hlsl, ("given_0", "result_0"))
    plan.write_text(f"slag-job 1\nentry test\ndispatch 1 1 1\nbuffer {names[0]} 4 1 - - in 3\nbuffer {names[1]} 4 {count + 1} - - out {' '.join(['0'] * (count + 1))}\n")
    is_fine, said = run(slagc, path, "-entry", "test", "-stage", "compute", "-run", plan)
    found = re.search(rf"(?m)^output {names[1]} \S+ (.*)", said)
    if not is_fine or not found:
        return None, said
    return [refused.get(k, int(word, 16)) for k, word in enumerate(found[1].split()[:count])], said


def compare(args, folder, number):
    """What kind of answers the compilers give to the calls of one program, in capitals if they differ, and a note about each."""
    lines, first, calls = program(number)
    ours, said = answers(args.slagc, args.slagc, folder / f"{number}-slag.slang", lines, first, len(calls))
    if not ours:
        return [("SLAG HAS NO ANSWER", said.strip().split("\n")[0])]
    theirs, said = answers(args.slangc, args.slagc, folder / f"{number}-upstream.slang", lines, first, len(calls))
    if not theirs:
        return [("UPSTREAM HAS NO ANSWER", said.strip().split("\n")[0])]
    rows = []
    for k, (call, a, b) in enumerate(zip(calls, ours, theirs)):
        if a != b:
            # In upstream an earlier call can decide which function this one means, so it is asked about this one alone.
            alone = ["" if 0 <= at - first + 1 < len(calls) and at - first + 1 != k else line for at, line in enumerate(lines)]
            found, _ = answers(args.slangc, args.slagc, folder / f"{number}-{k}-upstream.slang", alone, first, len(calls))
            if found and found[k] == a:
                rows.append(("the same, if upstream knows no other call", f"{call}: slag {a}, upstream {b} behind the other calls"))
                continue
        refusals = isinstance(a, str) + isinstance(b, str)
        same = ("the same type and function", "", "both refuse it with the same number")[refusals]
        other = ("ANOTHER TYPE OR FUNCTION", "ONLY SLAG REFUSES IT" if isinstance(a, str) else "ONLY UPSTREAM REFUSES IT", "ANOTHER NUMBER OF THE MESSAGE")[refusals]
        rows.append((same if a == b else other, f"{call}: slag {a}, upstream {b}"))
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--slagc", default=ROOT / "target/release/slagc")
    parser.add_argument("--slangc", default=os.environ.get("SLANG_BIN") and pathlib.Path(os.environ["SLANG_BIN"]) / "slangc")
    parser.add_argument("--programs", type=int, default=300)
    parser.add_argument("--first", type=int, default=0, help="the number of the first program")
    parser.add_argument("--keep", type=pathlib.Path, help="where to leave all files")
    parser.add_argument("--jobs", type=int, default=os.cpu_count())
    args = parser.parse_args()
    if not args.slangc:
        parser.error("neither --slangc nor SLANG_BIN says where upstream's compiler is")
    numbers = range(args.first, args.first + args.programs)
    with tempfile.TemporaryDirectory() as temporary, concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        folder = args.keep or pathlib.Path(temporary)
        folder.mkdir(parents=True, exist_ok=True)
        found = pool.map(lambda n: compare(args, folder, n), numbers)
        rows = [(n, kind, note) for n, some in zip(numbers, found) for kind, note in some]
    for kind, count in sorted(collections.Counter(kind for _, kind, _ in rows).items()):
        print(f"{count:5} {kind}")
    wrong = [row for row in rows if row[1].isupper()]
    for number, kind, note in wrong[:20]:
        print(f"    error: program {number}: {kind.lower()}: {note}")
    sys.exit(bool(wrong))


if __name__ == "__main__":
    main()
