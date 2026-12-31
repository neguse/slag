"""Compiles the programs of upstream's tests as a whole and in two halves, and compares what comes out.

    python3 tools/mono.py [--slagc <path>] [--source <folder>] [--keep <folder>] [<target> ...]

`-mono-ir` writes what the front half of the compiler gives to the back half, and `slagc` goes on from this file.
When the text loses something, the code of the second way differs, or the text cannot be read.
A program that only the back half refuses has a text as well, and has to be refused in the same way.
So both ways have to end with the same exit code, and to say the same numbers of errors and warnings.
How often they say a number does not count, because messages about one place of the source become one, and the text has no places.
A text also has to be the same when it is written again.
Upstream's sources are in the folder SLANG_SOURCE if no other is given.
Without targets, all of them are compared.
The exit code is 1 when a program differs, or when too few are compiled to say anything.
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

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGETS = ("spirv", "metal", "wgsl", "hlsl", "glsl", "dxil")
# Fewer programs than this for a target mean that the search for them is wrong.
LEAST = 1000
# How many programs are named for each way to differ.
SHOWN = 8
# The numbers of messages about variables that nothing has set, as in `crates/slag/src/told.rs`.
UNSET = {f"E{number}" for number in (41015, 41016, 41017, 41018, 41035)}


def entry(source):
    """The options that name the entry point, or nothing when the file has none."""
    if "[shader" in source:
        return []
    return ["-entry", "computeMain", "-stage", "compute"] if "computeMain" in source else None


def said(page):
    """The numbers in the messages with their severity."""
    return set(re.findall(r"^(error|warning)(?:\[(\w+)\])?:", page, re.M))


def compare(slagc, path, options, target, folder):
    """Whether the program has code, and how the two ways differ. `None` when the front half refuses it, because then there is no text."""
    one, two, text, again = (folder / name for name in ("one", "two", "a.mono-ir", "again"))
    # The text has no places of the source, so no line can be named.
    common = [*options, "-target", target, "-line-directive-mode", "none"]

    def run(file, *more):
        words = [slagc, file, *common, *more]
        return subprocess.run(words, capture_output=True, text=True, errors="replace", timeout=120)

    has_code = False
    try:
        first = run(path, "-o", one, "-mono-ir", text)
        if not text.exists():
            return None
        has_code = first.returncode == 0
        second = run(text, "-o", two, "-mono-ir", again)
        if first.returncode != second.returncode:
            line = (second.stderr.splitlines() or ["nothing"])[0]
            return has_code, f"exit code {second.returncode} and not {first.returncode}: {line}"
        whole, half = said(first.stderr), said(second.stderr)
        lost = whole - half
        if lost:
            # What the front half has said does not come again. It says everything before it gives a program to layout.
            lost -= said(run(path, "-no-codegen").stderr)
    except subprocess.TimeoutExpired:
        return has_code, "no answer in time"
    # An error takes the place of a warning with its number, and without places each of them stands for itself.
    new = {(severity, number) for severity, number in half - whole if ("error", number) not in whole}
    # When the front half has named a variable that nothing sets, the source leaves out what the passes say about its resources.
    # The passes say it with this number only, and nobody has named the variable to somebody who has only the text.
    if any(number in UNSET for _, number in whole):
        new.discard(("warning", "E41016"))
    for what, numbers in (("lost", lost), ("new", new)):
        if numbers:
            return has_code, f"{what} messages: {', '.join(sorted(' '.join(n) for n in numbers))}"
    # An entry point without anything in it can have no code at all.
    code, same = (f.read_bytes() if f.exists() else None for f in (one, two))
    if code != same:
        return has_code, "other code"
    return has_code, "" if text.read_bytes() == again.read_bytes() else "another text"


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--slagc", default=ROOT / "target/release/slagc", type=pathlib.Path)
    parser.add_argument("--source", default=os.environ.get("SLANG_SOURCE"), type=pathlib.Path)
    parser.add_argument("--keep", type=pathlib.Path, help="keep the files of programs that differ in this folder")
    parser.add_argument("targets", nargs="*", default=TARGETS)
    args = parser.parse_args()
    if args.source is None:
        sys.exit("name the folder of upstream's sources with --source or SLANG_SOURCE")
    slagc, tests = args.slagc.resolve(), args.source / "tests"
    files = sorted(p for p in tests.rglob("*") if p.suffix in (".slang", ".hlsl") and p.is_file())
    programs = [(p, entry(p.read_text(encoding="utf-8", errors="replace"))) for p in files]
    programs = [(p, options) for p, options in programs if options is not None]
    is_good = True
    with tempfile.TemporaryDirectory() as work:

        def judge(job):
            number, target, (path, options) = job
            folder = (args.keep or pathlib.Path(work)) / f"{target}-{number}"
            folder.mkdir(parents=True, exist_ok=True)
            found = compare(slagc, path, options, target, folder)
            if not (found and found[1] and args.keep):
                for file in folder.iterdir():
                    file.unlink()
                folder.rmdir()
            return found

        for target in args.targets:
            jobs = [(i, target, program) for i, program in enumerate(programs)]
            with concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:
                found = list(pool.map(judge, jobs))
            wrong = collections.defaultdict(list)
            count = collections.Counter()
            for (_, _, (path, _)), result in zip(jobs, found):
                if result is None:
                    continue
                has_code, what = result
                count[has_code, not what] += 1
                if what:
                    wrong[what].append(path.relative_to(tests).as_posix())
            compiled, refused = (count[k, True] + count[k, False] for k in (True, False))
            print(
                f"{target}: from the text, {count[True, True]} of {compiled} programs give the same code,"
                f" and {count[False, True]} of {refused} are refused in the same way"
            )
            for what, paths in sorted(wrong.items(), key=lambda w: -len(w[1])):
                print(f"  {len(paths)} times {what}: {', '.join(paths[:SHOWN])}")
            if compiled < LEAST:
                print(f"  only {compiled} programs are compiled, so this says too little")
            is_good &= not wrong and compiled >= LEAST
            sys.stdout.flush()
    sys.exit(0 if is_good else 1)


if __name__ == "__main__":
    main()
