#!/usr/bin/env python3
"""Measures what the compilation of a shader takes, against upstream and the budget of docs/architecture.md.

    python3 tools/cost.py --out FOLDER [--upstream FOLDER] [--target NAME ...] [--root FOLDER COLLECTION ...]

Without a collection, the shaders are the compute shaders of upstream's tests, which lie in the folder SLANG_SOURCE.
A collection is a file in `tools/shader-collections`, whose repositories `--root` holds as `tools/shader_collections.py` wants them.
`--upstream` is the folder with `include` and `lib` of upstream's release. Without it, the one with the programs in SLANG_BIN is taken.
slag is built here, in the form that applications embed.

A shader counts when both compile it.
Each one gets a new session, and the files that it imports are read again, as when a host compiles only this one.
Both libraries take turns in one process, so that whatever else the machine does slows down both.
The heap is what `malloc` has given at most, and a second process counts it, because counting takes time. Only macOS can do that.
`--out` gets a table for each target, with the milliseconds and the bytes of each shader for both.
The exit code is 1 when slag takes more than the budget allows.
"""

import argparse
import concurrent.futures
import json
import os
import pathlib
import re
import subprocess
import sys

import shader_collections

TOOLS = pathlib.Path(__file__).resolve().parent
IS_MAC = sys.platform == "darwin"
MIB = 1 << 20
# What a session may take, in milliseconds and in bytes. Everything else is measured against upstream.
MOST_FOR_START = (1, MIB)
# The time of a shader is the shortest of so many rounds.
ROUNDS = 3


def run(*words, **options):
    return subprocess.run([str(w) for w in words], check=True, text=True, stdout=subprocess.PIPE, **options).stdout


def tests(folder):
    """The shaders of upstream whose results its tests compare."""
    for path in sorted(p for p in folder.rglob("*.slang") if p.is_file()):
        text = path.read_text(errors="replace")
        if "COMPARE_COMPUTE" in text and re.search(r"\bvoid\s+computeMain\s*\(", text):
            yield path, "computeMain", "compute", []


def collection(name, root, out):
    described = json.loads((shader_collections.FOLDER / f"{name}.json").read_text())
    shader_collections.check_revisions(described, root)
    folder = out / name
    folder.mkdir(exist_ok=True)
    return shader_collections.programs(described, root, folder)


def lines_of(shaders):
    """The shaders as `cost.cpp` wants them."""
    for file, entry, stage, options in shaders:
        words = iter(options)
        joined = [w + next(words) if w in ("-I", "-D") else w for w in words]
        yield "\t".join([str(file), stage, entry, *joined])


def build(out, upstream):
    """Gives the program that measures, and what counts the heap."""
    run(sys.executable, TOOLS / "package.py", "--out", out / "package")
    [slag] = (out / "package").glob("*/libslag.a")
    [library] = (f for f in (upstream / "lib").glob("libslang-compiler.*") if not f.is_symlink() and f.suffix != ".dwarf")
    program, heap = out / "cost", out / "heap.dylib"
    words = ["-std=c++17", "-O2", "-I", upstream / "include", "-I", out / "package/include", TOOLS / "cost.cpp"]
    run("c++", *words, slag, library, f"-Wl,-rpath,{library.parent}", "-ldl", "-lpthread", "-o", program)
    if not IS_MAC:
        return program, None
    run("cc", "-O2", "-dynamiclib", TOOLS / "heap.c", "-o", heap)
    return program, heap


def measure(program, target, shaders, rounds, heap=None, names="shaders.tsv"):
    """What the start takes, and what the shaders take: four numbers for each, or none when one of the two does not compile it."""
    shaders, dropped = list(shaders), []
    names = program.with_name(names)
    environment = dict(os.environ, **({"DYLD_INSERT_LIBRARIES": str(heap)} if heap else {}))
    while True:
        names.write_text("".join(f"{line}\n" for line in shaders))
        words = [str(w) for w in (program, target, names, rounds)]
        done = subprocess.run(words, text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=environment)
        if done.returncode == 0:
            break
        last = re.findall(r"^(upstream|slag) (\d+)$", done.stderr, re.M)
        if not last or last[-1][0] == "slag":
            at = shaders[int(last[-1][1])] if last else "the start"
            sys.exit(f"{done.stderr[-2000:]}cost {target} ended with {done.returncode} at {at}")
        # Upstream ends the process with some of its own tests.
        dropped.append(shaders.pop(int(last[-1][1])))
    start, *rest = [[float(n) for n in line.split()] for line in done.stdout.splitlines()]
    return start, dict([*zip(shaders, rest), *((s, []) for s in dropped)])


def compiled_by_both(program, target, shaders):
    """Without the others, a shader that ends the process or compiles nowhere costs time only once."""
    jobs = os.cpu_count()
    parts = [(shaders[i::jobs], f"part-{i}.tsv") for i in range(jobs)]
    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        found = pool.map(lambda p: measure(program, target, p[0], 1, names=p[1])[1], parts)
        good = {shader for part in found for shader, numbers in part.items() if numbers}
    return [s for s in shaders if s in good]


def at(values, part):
    return sorted(values)[min(len(values) - 1, int(len(values) * part))]


def judge(target, times, heaps):
    """Prints the numbers beside the budget. Gives what is over it."""
    over = []

    def line(what, ours, theirs, most, unit):
        is_over = ours > most
        print(f"{target:6} {what:34} {ours:8.2f} {unit:3}  upstream {theirs:8.2f} {unit}{'  OVER THE BUDGET' if is_over else ''}", flush=True)
        if is_over:
            over.append(f"{target}: {what}")

    start, known = times[0], times[1].values()
    line("start", start[1], start[0], MOST_FOR_START[0], "ms")
    for what, part in (("a shader, median", 0.5), ("a shader, 95 of 100", 0.95)):
        theirs, ours = (at([n[i] for n in known], part) for i in (0, 1))
        line(what, ours, theirs, theirs, "ms")
    if heaps:
        start, known = heaps[0], heaps[1].values()
        line("heap of the start", start[3] / MIB, start[2] / MIB, MOST_FOR_START[1] / MIB, "MiB")
        for what, part in (("heap for a shader, median", 0.5), ("heap for a shader, largest", 1)):
            theirs, ours = (at([n[i] for n in known], part) / MIB for i in (2, 3))
            line(what, ours, theirs, theirs, "MiB")
        # The heap is the same each time, so unlike the time it can be compared for each shader.
        for shader, n in heaps[1].items():
            if n[3] > n[2]:
                name = pathlib.Path(shader.split("\t")[0]).name
                line(f"heap for {name}", n[3] / MIB, n[2] / MIB, n[2] / MIB, "MiB")
    return over


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--out", type=pathlib.Path, required=True)
    parser.add_argument("--upstream", type=pathlib.Path)
    parser.add_argument("--target", action="append", choices=["spirv", "metal", "wgsl", "hlsl", "glsl"])
    parser.add_argument("--root", type=pathlib.Path)
    parser.add_argument("collections", nargs="*", metavar="COLLECTION")
    options = parser.parse_args()
    if bool(options.root) != bool(options.collections):
        parser.error("collections and --root belong together")
    upstream = options.upstream or pathlib.Path(os.environ["SLANG_BIN"]).parent
    out = options.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    if options.collections:
        shaders = [s for name in options.collections for s in collection(name, options.root.resolve(), out)]
    else:
        shaders = tests(pathlib.Path(os.environ["SLANG_SOURCE"]).resolve() / "tests")
    shaders = list(lines_of(shaders))
    program, heap = build(out, upstream.resolve())
    over = []
    for target in options.target or ["spirv", "metal"]:
        good = compiled_by_both(program, target, shaders)
        print(f"{target:6} {len(good)} of {len(shaders)} shaders are compiled by both", flush=True)
        times = measure(program, target, good, ROUNDS)
        heaps = measure(program, target, good, 1, heap) if heap else None
        lines = ["path\tentry point\tupstream ms\tslag ms\tupstream bytes\tslag bytes"]
        for shader, numbers in times[1].items():
            path, _, entry, *_ = shader.split("\t")
            counted = heaps[1][shader][2:] if heaps else []
            lines.append("\t".join([path, entry, *(f"{n:.3f}" for n in numbers[:2]), *(f"{n:.0f}" for n in counted)]))
        (out / f"{target}.tsv").write_text("\n".join(lines) + "\n")
        over += judge(target, times, heaps)
    if not heap:
        print("attention: nobody has counted the heap, which only macOS can do")
    if over:
        sys.exit("over the budget: " + "; ".join(over))


if __name__ == "__main__":
    main()
