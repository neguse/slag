"""Compares where slag's reflection and the compilers of the platforms put the fields of structs in buffers.

    python3 tools/places.py [--slagc <path>] [--slangc <path>] [--programs <number>] [--first <number>] [--keep <folder>] [<target> ...]

A host writes a field where the reflection says, and a shader reads it where the compiler of the platform has put it.
Nothing fails when the two differ, so this asks those compilers about structs that are made at random.
A number stands for one program, which is the same on every machine.
`spirv-dis` tells the places in SPIR-V, also in what `glslangValidator` and `naga` make of GLSL and WGSL. `dxc` lists them, and `metal-run` asks Metal.
A target whose programs are not on the path is left out, and the summary says so.
The reflection also has to be that of upstream's compiler, which is the one in the folder SLANG_BIN if no other is given.
The exit code is 1 when a place differs or a program does not compile.
"""

import argparse
import concurrent.futures
import json
import math
import os
import pathlib
import random
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent

WORDS = ["float", "int", "uint", "bool"]
SHORT = ["half", "int16_t", "uint16_t"]
LONG = ["int64_t", "uint64_t"]
BYTES = ["int8_t", "uint8_t"]
POINTER = "Far*"
SCALAR, DIRECT3D = "-fvk-use-scalar-layout", "-fvk-use-dx-layout"
# For each target the ending of its files, the programs that tell the places, the types that it has, and the rules that it can follow.
TARGETS = {
    "spirv": ("spv", ["spirv-dis"], WORDS + SHORT + LONG + BYTES + ["double", POINTER], [None, SCALAR, DIRECT3D]),
    "glsl": ("comp", ["glslangValidator", "spirv-dis"], WORDS + SHORT + LONG + BYTES + ["double", POINTER], [None, SCALAR]),
    "wgsl": ("wgsl", ["naga", "spirv-dis"], WORDS + ["half"], [None]),
    "metal": ("metal", ["metal-run"], WORDS + SHORT + LONG + BYTES + [POINTER], [None]),
    "hlsl": ("hlsl", ["dxc"], WORDS + SHORT + LONG + ["double"], [None]),
}
# In these languages a vector has to lie at a multiple of its size, and one of three numbers at a multiple of four.
IS_ALIGNED = ("glsl", "wgsl")
# Where slag tells something else than upstream.
# DXC rounds up the size of a struct in a structured buffer. In MSL, a `float3` has to be smaller where another member uses the rest of its register.
ON_PURPOSE = {"hlsl": "/(from|first|second)/", "metal": "/registers/"}
# The way to the element behind the one whose fields are shown.
NEXT = "[next]"
MOST_VALUES = 100


def program(number, target):
    """A shader that copies structs out of a constant buffer and between structured buffers."""
    r = random.Random(f"{number} {target}")
    # Structs with nothing but words are the usual ones, and others hide what goes wrong with them.
    kinds = TARGETS[target][2] if r.random() < 0.7 else WORDS

    def simple():
        s, form = r.choice(kinds), r.random()
        if form < 0.35 or s == POINTER:
            return s
        if form < 0.8 or s not in ("float", "half", "double"):
            return f"{s}{r.randint(2, 4)}"
        order = r.choice(["", "row_major ", "column_major "])
        return f"{order}{s}{r.randint(2, 4)}x{r.randint(2, 4)}"

    def field(i):
        ty = r.choice(list(structs)) if structs and r.random() < 0.3 else simple()
        sizes = [r.randint(1, 3) for _ in range(r.choice([0, 0, 0, 0, 1, 1, 2]))]
        # The GPU of a virtual Mac cannot take a program that copies many hundreds of values.
        if structs.get(ty, 1) * math.prod(sizes) > MOST_VALUES:
            sizes = []
        # Metal does not tell how far the elements of an array lie apart that are pointers or hold some.
        if ty in pointers and target == "metal":
            sizes = []
        return f"    {ty} f{i}{''.join(f'[{n}]' for n in sizes)};", structs.get(ty, 1) * math.prod(sizes)

    # How many numbers, vectors and matrices each struct holds, and the types that are pointers or hold some.
    structs, pointers, lines = {}, {POINTER}, ["struct Far { float x; };"]
    for _ in range(r.randint(1, 4)):
        whole = f"T{len(structs)}"
        fields = [field(i) for i in range(r.randint(1, 5))]
        lines += [f"struct {whole}", "{", *(line for line, _ in fields), "};"]
        structs[whole] = sum(count for _, count in fields)
        if any(line.split()[0] in pointers for line, _ in fields):
            pointers.add(whole)
    lines += [f"ConstantBuffer<{whole}> block;", f"StructuredBuffer<{whole}> from;", f"RWStructuredBuffer<{whole}> first, second;"]
    registers, copies = [], []
    # Each register holds one or two vectors that leave no component between them.
    for register in sorted(r.sample(range(8), r.randint(1, 4))):
        at = r.randint(0, 2)
        while at < 4:
            fits = [n for n in range(1, 5 - at) if target not in IS_ALIGNED or at % [1, 2, 4, 4][n - 1] == 0]
            n = r.choice(fits)
            ty = r.choice(WORDS) + (str(n) if n > 1 else "")
            registers.append(f"    {ty} r{len(registers)} : packoffset(c{register}.{'xyzw'[at]});")
            copies.append(f"    seen[{len(registers) - 1}] = r{len(registers) - 1}{'.x' if n > 1 else ''} ? 1 : 0;")
            at += n
    lines += ["cbuffer registers", "{", *registers, "}", "RWStructuredBuffer<uint> seen;"]
    lines += [
        '[shader("compute")]',
        "[numthreads(1, 1, 1)]",
        "void main(uint3 id : SV_DispatchThreadID)",
        "{",
        "    first[id.x] = from[id.y];",
        "    second[id.x] = block;",
        *copies,
        "}",
    ]
    return "\n".join(lines) + "\n"


def bare(name):
    """The name in the source of what has got a number."""
    return re.sub(r"_\d+$", "", name)


def told(reflection):
    """The first bytes of all numbers, vectors and matrices in structs, by buffer. Of an array, the first two elements stand for all."""
    found = {}

    def walk(t, at, path, places):
        if t["kind"] == "struct":
            for f in t["fields"]:
                # What the reflection gives no room has no binding.
                walk(f["type"], at + f.get("binding", {"offset": 0})["offset"], f"{path}.{f['name']}", places)
        elif t["kind"] == "array":
            for i in range(min(2, t["elementCount"])):
                walk(t["elementType"], at + i * t["uniformStride"], f"{path}[{i}]", places)
        else:
            places[path] = at

    for p in reflection["parameters"]:
        places, is_block = {}, p["type"]["kind"] == "constantBuffer"
        inner = p["type"]["elementType" if is_block else "resultType"]
        if inner["kind"] != "struct":
            continue
        walk(inner, 0, "", places)
        if not is_block:
            # Elements lie as close together as their alignment allows.
            size = next(s for s in inner["sizes"] if s["kind"] == "uniform")
            places[NEXT] = -(-size["value"] // size["alignment"]) * size["alignment"]
        found[p["name"]] = places
    return found


def read_spirv(text, is_wrapped=False):
    """The same from a disassembled module. `is_wrapped` says that each constant buffer is inside of one more struct."""
    names, members, offsets, strides, types, variables = {}, {}, {}, {}, {}, {}
    for w in map(str.split, text.splitlines()):
        if w[:1] == ["OpName"]:
            names[w[1]] = bare(w[2].strip('"'))
        elif w[:1] == ["OpMemberName"]:
            members[w[1], int(w[2])] = bare(w[3].strip('"'))
        elif w[:1] == ["OpMemberDecorate"] and w[3] == "Offset":
            offsets[w[1], int(w[2])] = int(w[4])
        elif w[:1] == ["OpDecorate"] and w[2] == "ArrayStride":
            strides[w[1]] = int(w[3])
        elif w[1:3] == ["=", "OpVariable"] and w[4] in ("Uniform", "StorageBuffer"):
            variables[w[0]] = w[3]
        elif w[1:3] == ["=", "OpConstant"] or w[1:2] == ["="] and w[2].startswith("OpType"):
            types[w[0]] = w[2:]

    def walk(t, at, path, places):
        kind, *inner = types[t]
        if kind == "OpTypeStruct":
            for i, m in enumerate(inner):
                name = members.get((t, i), "")
                # Elements that are farther apart than their size are inside of a struct of their own.
                walk(m, at + offsets[t, i], path if name == "value" else f"{path}.{name}", places)
        elif kind == "OpTypeArray":
            for i in range(min(2, int(types[inner[1]][2]))):
                walk(inner[0], at + i * strides[t], f"{path}[{i}]", places)
        else:
            places[path] = at

    found = {}
    for v, pointer in variables.items():
        places, t = {}, types[pointer][2]
        inner = types[t][1]
        if types[inner][0] == "OpTypeRuntimeArray":
            walk(types[inner][1], 0, "", places)
            places[NEXT] = strides[inner]
        else:
            walk(inner if is_wrapped else t, 0, "", places)
        found[names[v]] = places
    return found


def read_dxc(text):
    """The same from the lists in front of what `dxc` prints. They show arrays without their elements."""
    found, name, depth, open_structs = {}, None, 0, []
    for line in text.splitlines():
        start = re.match(r"; (Resource bind info for|cbuffer) (\S+)", line)
        if start:
            # In front of the fields stands the name of the element or, in a constant buffer, those of the block and the variable.
            name, depth, open_structs = bare(start[2]), 1 if start[1].startswith("R") else 2, [{}]
            continue
        words = line[1:].strip()
        if name is None or not words:
            continue
        if words == "{":
            open_structs.append({})
            continue
        m = re.match(r"(\}?).*?([$\w]+)(?:\[\d+\])?;+\s*; Offset:\s*(\d+)(?:\s*Size:\s*(\d+))?", words)
        if not m:
            continue
        path, at = f".{bare(m[2])}", int(m[3])
        if m[1]:
            inner = open_structs.pop()
            open_structs[-1].update((path + p, a) for p, a in inner.items())
        else:
            open_structs[-1][path] = at
        if m[4]:
            found[name] = {re.sub(r"^(\.[$\w]+){%d}" % depth, "", p): a for p, a in open_structs[-1].items()}
            if depth == 1:
                found[name][NEXT] = int(m[4])
            name = None
    return found


def read_metal(text):
    """The same from what `metal-run` prints about the bindings of a function."""
    found = {}
    for w in map(str.split, text.splitlines()):
        if w[0] == "binding" and w[3] == "buffer":
            found[bare(w[5])] = {NEXT: int(w[7])}
        elif w[0] == "member":
            name, *path = w[2].split(".")
            # MSL has arrays as structs of the library.
            parts = [re.sub(r"^\w+", lambda m: bare(m[0]), p) for p in path]
            found[bare(name)]["".join(f".{p}" for p in parts).replace(".__elems", "")] = int(w[3])
    return found


def run(*command):
    done = subprocess.run([str(c) for c in command], capture_output=True, text=True, errors="replace", timeout=120)
    if done.returncode:
        first = re.search(r"(?im)^.*error.*$", done.stdout + done.stderr)
        raise RuntimeError(f"{pathlib.Path(command[0]).name}: {first[0] if first else done.stderr or done.returncode}")
    return done.stdout + done.stderr


def read(target, code):
    """What the compiler for the target says about a file."""
    if target == "hlsl":
        return read_dxc(run("dxc", "-T", "cs_6_2", "-enable-16bit-types", "-E", "main", code))
    if target == "metal":
        plan = code.with_suffix(".plan")
        plan.write_text(f"program code {code}\ncompute job code main_0 1 1 1 1 1 1\nbindings job\n")
        return read_metal(run("metal-run", plan))
    module = code.with_suffix(".spv")
    if target == "glsl":
        run("glslangValidator", "-V", "--target-env", "vulkan1.3", "-o", module, code)
    if target == "wgsl":
        run("naga", "--generate-debug-symbols", code, module)
    return read_spirv(run("spirv-dis", "--raw-id", module), target == "wgsl")


def compare(ours, theirs, has_elements):
    """What is at another place, by the name of the buffer and the way to the field, and how many places are the same."""
    wrong, same = [], 0
    for name, places in ours.items():
        for path, at in places.items():
            if not has_elements:
                if "[1]" in path:
                    continue
                path = path.replace("[0]", "")
            # A matrix can be an array of its rows, and then its first number has the lowest place.
            there = [a for p, a in theirs.get(name, {}).items() if p == path or p.startswith((f"{path}[", f"{path}."))]
            if not there:
                wrong.append(f"nothing tells where {name}{path} is")
            elif min(there) != at:
                wrong.append(f"{name}{path} is at {min(there)}, but the reflection says {at}")
            else:
                same += 1
    return wrong, same


def differences(ours, theirs, path=""):
    """Where two reflections differ."""
    if isinstance(ours, dict) and isinstance(theirs, dict) and ours.keys() == theirs.keys():
        for key in ours:
            yield from differences(ours[key], theirs[key], f"{path}/{key}")
    elif isinstance(ours, list) and isinstance(theirs, list) and len(ours) == len(theirs):
        for i, (a, b) in enumerate(zip(ours, theirs)):
            yield from differences(a, b, f"{path}/{a.get('name', i) if isinstance(a, dict) else i}")
    elif ours != theirs:
        yield f"{path}: {str(ours)[:80]}, and upstream has {str(theirs)[:80]}"


def judge(options, folder, target, rules, number):
    """What is wrong with one program, and how many places were compared."""
    source = folder / f"{target}{rules or ''}-{number}.slang"
    source.write_text(program(number, target))
    code, reflection = source.with_suffix(f".{TARGETS[target][0]}"), source.with_suffix(".json")
    words = [source, "-target", target, *([rules] if rules else [])]
    try:
        said = run(options.slagc, *words, "-reflection-json", reflection, "-o", code)
        # Direct3D does not take elements as large as these, so its compiler tells nothing about them.
        if "[E55204]" in said:
            return [], 0
        ours = json.loads(reflection.read_text())
        wrong, same = compare(told(ours), read(target, code), target != "hlsl")
        # Direct3D has no pointers, so upstream's reflection gives them no room by its rules, although its code does.
        if options.slangc and not (rules == DIRECT3D and POINTER in source.read_text()):
            other = source.with_suffix(".upstream.json")
            run(options.slangc, *words, "-no-codegen", "-reflection-json", other)
            found = differences(ours["parameters"], json.loads(other.read_text())["parameters"])
            wrong += [f for f in found if not re.match(ON_PURPOSE.get(target, "$"), f)]
    except RuntimeError as error:
        return [str(error)], 0
    if not wrong and not options.keep:
        for file in folder.glob(f"{source.stem}.*"):
            file.unlink()
    return wrong, same


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--slagc", default=ROOT / "target/release/slagc")
    parser.add_argument("--slangc", default=os.environ.get("SLANG_BIN") and pathlib.Path(os.environ["SLANG_BIN"]) / "slangc")
    parser.add_argument("--programs", type=int, default=100, help="how many for each target and each of its rules")
    parser.add_argument("--first", type=int, default=0, help="the number of the first program")
    parser.add_argument("--keep", type=pathlib.Path, help="where to leave all files")
    parser.add_argument("targets", nargs="*", metavar="target")
    options = parser.parse_args()
    with tempfile.TemporaryDirectory() as temporary, concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:
        folder = options.keep or pathlib.Path(temporary)
        folder.mkdir(parents=True, exist_ok=True)
        is_good = True
        for target in options.targets or TARGETS:
            _, programs, _, all_rules = TARGETS[target]
            missing = [name for name in programs if not shutil.which(name)]
            if missing:
                print(f"{target}: not checked, because there is no '{missing[0]}'")
                continue
            for rules in all_rules:
                numbers = range(options.first, options.first + options.programs)
                results = list(pool.map(lambda n: judge(options, folder, target, rules, n), numbers))
                bad = [(n, wrong) for n, (wrong, _) in zip(numbers, results) if wrong]
                is_good &= not bad
                print(f"{target} {rules or 'as usual'}: {sum(n for _, n in results)} places in {len(results)} programs, {len(bad)} programs differ")
                for n, wrong in bad[:5]:
                    print(f"    error: program {n}: {'; '.join(wrong[:3])}")
    sys.exit(not is_good)


if __name__ == "__main__":
    main()
