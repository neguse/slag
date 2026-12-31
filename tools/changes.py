"""Compiles many programs with two versions of slagc, and shows where what they give is different.

    python3 tools/changes.py --old PATH --new PATH [--root FOLDER [--fetch]] [--part N/M] [--jobs N] [--out FILE]

The programs are those of the public collections, if `--root` says where `tools/shader_collections.py` finds them, and those of `tools/odd_programs.py`.
With `--fetch`, collections that are not there are fetched first.
Each program is compiled for each target. What counts is the exit code, the code, the reflection data and the messages.
Tests only see what somebody has thought of, and most mistakes of a change are elsewhere.
So somebody has to look at every kind of difference that this shows, and to know why it is meant.
The summary goes to the output. `--out` gets all differences, with the lines that are not the same.
The exit code is 1 when only the new version has a mistake of its own: it reports one, ends without a reason, or does not end.
"""

import argparse
import collections
import concurrent.futures
import dataclasses
import difflib
import json
import os
import pathlib
import re
import subprocess
import tempfile

import odd_programs
import shader_collections

TARGETS = ("spirv", "glsl", "metal", "wgsl", "hlsl", "dxil")
MESSAGE = re.compile(r"^(?:error|warning)\[[^\]]*\][^\n]*", re.MULTILINE)
# What ends in another way than one of these has not ended by itself. The last one says that slag does not support something.
ENDS = (0, 1, 2, 77)
LONGEST = 120
# How many lines of a difference are worth reading before the next program.
SHOWN = 40


@dataclasses.dataclass(frozen=True)
class Program:
    collection: str
    path: pathlib.Path
    entry: str = ""
    stage: str = ""
    options: tuple = ()

    def name(self):
        return " ".join(filter(None, [self.collection, self.path.name, self.entry]))


@dataclasses.dataclass(frozen=True)
class Answer:
    code: object
    output: bytes
    layout: bytes
    messages: str

    def is_broken(self):
        return self.code not in ENDS or "error[S0002]" in self.messages


def all_programs(root, fetch, folder):
    found = []
    for file in sorted(shader_collections.FOLDER.glob("*.json")) if root else []:
        collection = json.loads(file.read_text())
        if fetch:
            shader_collections.fetch(collection, root)
        shader_collections.check_revisions(collection, root)
        # Some collections get a file with more text in front, whose name is in the messages.
        with_prelude = folder / file.stem
        with_prelude.mkdir()
        for path, entry, stage, options in shader_collections.programs(collection, root, with_prelude):
            found.append(Program(file.stem, path, entry, stage, tuple(options)))
    for name, programs in odd_programs.SETS.items():
        (folder / name).mkdir()
        for program, text in programs():
            path = folder / name / f"{program}.slang"
            path.write_text(text, encoding="utf-8")
            found.append(Program(name, path))
    return found


def answer(slagc, program, target, folder):
    code, layout = folder / "code", folder / "layout"
    command = [slagc, str(program.path), *program.options, "-target", target, "-o", str(code), "-reflection-json", str(layout)]
    if program.entry:
        command += ["-entry", program.entry, "-stage", program.stage]
    try:
        done = subprocess.run(command, capture_output=True, stdin=subprocess.DEVNULL, timeout=LONGEST)
        ended, said = done.returncode, (done.stdout + done.stderr).decode(errors="replace").replace(str(folder), "")
    except subprocess.TimeoutExpired:
        ended, said = "no end", ""
    read = lambda file: file.read_bytes() if file.exists() else b""
    result = Answer(ended, read(code), read(layout), said)
    code.unlink(missing_ok=True)
    layout.unlink(missing_ok=True)
    return result


def compare(slagcs, program, target):
    """What the two versions say, if it is not the same."""
    with tempfile.TemporaryDirectory() as folder:
        old, new = (answer(slagc, program, target, pathlib.Path(folder)) for slagc in slagcs)
    return None if old == new else (program, target, old, new)


def lines_of(old, new):
    """The lines in which the outputs differ, as far as they are texts."""
    texts = [a.decode(errors="replace").splitlines() for a in (old, new)]
    if any(b"\0" in a for a in (old, new)):
        return [f"{len(old)} bytes before, {len(new)} now"]
    found = [line for line in difflib.unified_diff(*texts, lineterm="", n=1) if not line.startswith(("---", "+++"))]
    return found[:SHOWN] + ["…"] * (len(found) > SHOWN)


def kind(old, new):
    """What differences with the same cause have in common, so that one of them can stand for the others."""
    before, after = (collections.Counter(MESSAGE.findall(a.messages)) for a in (old, new))
    plain = lambda sign, texts: [sign + re.sub(r"'[^']*'|\d+", "…", text) for text in sorted(texts)]
    said = plain("- ", before - after) + plain("+ ", after - before)
    if old.code != new.code:
        said.insert(0, f"exit code {old.code} → {new.code}")
    parts = [name for name in ("output", "layout") if getattr(old, name) != getattr(new, name)]
    if parts and old.code == new.code:
        said.append("another " + " and ".join(parts))
    return "; ".join(said) or "the messages say it in other words"


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--old", required=True)
    parser.add_argument("--new", required=True)
    parser.add_argument("--root", type=pathlib.Path)
    parser.add_argument("--fetch", action="store_true")
    parser.add_argument("--part", default="1/1")
    parser.add_argument("--jobs", type=int, default=os.cpu_count())
    parser.add_argument("--out", type=pathlib.Path)
    args = parser.parse_args()
    part, parts = map(int, args.part.split("/"))
    with tempfile.TemporaryDirectory() as folder, concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        programs = all_programs(args.root, args.fetch, pathlib.Path(folder))[part - 1 :: parts]
        jobs = [(program, target) for program in programs for target in TARGETS]
        found = [d for d in pool.map(lambda job: compare((args.old, args.new), *job), jobs) if d]
    counts = collections.Counter(program.collection for program in programs)
    print(", ".join(f"{name} {count}" for name, count in counts.items()), "programs")
    print(f"{len(jobs)} conversions, {len(found)} differ")
    kinds = collections.defaultdict(list)
    for difference in found:
        kinds[kind(*difference[2:])].append(difference)
    for why, some in sorted(kinds.items(), key=lambda item: -len(item[1])):
        print(f"\n{len(some)} times: {why}")
        for program, target, _, _ in some[:3]:
            print(f"    {program.name()} for {target}")
    broken = [d for d in found if d[3].is_broken() and not d[2].is_broken()]
    print(f"\n{len(broken)} of them are mistakes that only the new version has")
    if args.out:
        with open(args.out, "w", encoding="utf-8") as out:
            for program, target, old, new in found:
                out.write(f"{program.name()} for {target}: {kind(old, new)}\n    {program.path} {' '.join(program.options)}\n")
                for name in ("messages", "output", "layout"):
                    before, after = (v.encode() if isinstance(v, str) else v for v in (getattr(old, name), getattr(new, name)))
                    if before != after:
                        out.writelines(f"        {line}\n" for line in lines_of(before, after))
    raise SystemExit(bool(broken))


if __name__ == "__main__":
    main()
