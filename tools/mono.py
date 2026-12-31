"""Compiles the programs of upstream's tests as a whole and in two halves, and compares the code.

    python3 tools/mono.py [--slagc <path>] [--source <folder>] [--keep <folder>] [<target> ...]

`-mono-ir` writes what the front half of the compiler gives to the back half, and `slagc` goes on from this file.
When the text loses something, the code of the second way differs, or the text cannot be read.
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
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGETS = ("spirv", "metal", "wgsl", "hlsl", "glsl", "dxil")
# Fewer programs than this for a target mean that the search for them is wrong.
LEAST = 1000
# How many programs are named for each way to differ.
SHOWN = 8


def entry(source):
    """The options that name the entry point, or nothing when the file has none."""
    if "[shader" in source:
        return []
    return ["-entry", "computeMain", "-stage", "compute"] if "computeMain" in source else None


def compare(slagc, path, options, target, folder):
    """How the code of the two ways differs. Empty when it does not, and `None` when there is none."""
    one, two, text, again = (folder / name for name in ("one", "two", "a.mono-ir", "again"))
    # The text has no places of the source, so no line can be named.
    common = [*options, "-target", target, "-line-directive-mode", "none"]

    def run(file, code, mono):
        words = [slagc, file, *common, "-o", code, "-mono-ir", mono]
        return subprocess.run(words, capture_output=True, text=True, errors="replace", timeout=120)

    try:
        if run(path, one, text).returncode != 0 or not one.exists():
            return None
        done = run(text, two, again)
    except subprocess.TimeoutExpired:
        return "no answer in time"
    if done.returncode != 0:
        return f"the back half says: {(done.stderr.splitlines() or ['nothing'])[0]}"
    if one.read_bytes() != two.read_bytes():
        return "other code"
    return "" if text.read_bytes() == again.read_bytes() else "another text"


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
            if not (found and args.keep):
                for file in folder.iterdir():
                    file.unlink()
                folder.rmdir()
            return found

        for target in args.targets:
            jobs = [(i, target, program) for i, program in enumerate(programs)]
            with concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:
                found = list(pool.map(judge, jobs))
            wrong = collections.defaultdict(list)
            for (_, _, (path, _)), what in zip(jobs, found):
                if what:
                    wrong[what].append(path.relative_to(tests).as_posix())
            compiled = sum(what is not None for what in found)
            differ = sum(map(len, wrong.values()))
            print(f"{target}: {compiled - differ} of {compiled} programs give the same code from the text")
            for what, paths in sorted(wrong.items(), key=lambda w: -len(w[1])):
                print(f"  {len(paths)} times {what}: {', '.join(paths[:SHOWN])}")
            if compiled < LEAST:
                print(f"  only {compiled} programs are compiled, so this says too little")
            is_good &= not wrong and compiled >= LEAST
            sys.stdout.flush()
    sys.exit(0 if is_good else 1)


if __name__ == "__main__":
    main()
