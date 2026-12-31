"""Compiles public collections of shaders with slag and with upstream's compiler, and compares what comes out.

    python3 tools/shader_collections.py --root FOLDER --slangc PATH --out FOLDER [--slagc PATH] [--target NAME ...] [COLLECTION ...]

Each file in `tools/shader-collections` describes one collection: its repositories with their revisions, which files hold programs, and how those are compiled.
`--root` holds the repositories as `HOST/OWNER/NAME`, as `ghq` arranges them. Nothing is fetched here.
A program counts for a target when upstream compiles it and the validators of `tools/validate.py` accept that code.
Then slag has to compile it too, the validators have to accept the code of slag, and both have to describe the same parameters and layouts.
`--out` keeps the code, the messages and a table with all results. The answers of upstream there are used again the next time, unless another judge or `tools/validate.py` has changed since.
Without `--slagc` the path comes from the variable SLAGC, as `tools/device.py record` sets it.
The exit code is 1 when a program that counts fails.
"""

import argparse
import collections
import concurrent.futures
import hashlib
import json
import os
import pathlib
import re
import subprocess
import sys

import validate

FOLDER = pathlib.Path(__file__).resolve().parent / "shader-collections"
# How the judges are called, which changes what they say as much as the choice of the judge does.
JUDGING = pathlib.Path(validate.__file__).read_text()
# What may stand between a marked function's attribute and its name: further attributes, words and the type of its result.
BETWEEN = r"\s*(?:\[(?:[^\[\]]|\[[^\]]*\])*\]\s*)*(?:(?:public|func)\s+)*(?:[\w:]+(?:<[^>]*>)?\s+)?(\w+)\s*(?:<[^>]*>\s*)?\("
MARKED = re.compile(r'\[\s*shader\s*\(\s*"(\w+)"\s*\)\s*\]' + BETWEEN)
COMPUTE = re.compile(r"\[\s*numthreads\s*\([^)]*\)\s*\]" + BETWEEN, re.IGNORECASE)
MAIN = re.compile(r"^[ \t]*(?:\[[^\]]*\]\s*)*[\w<>:]+\s+(main|[vgp]sMain\w*|[vf]s_main)\s*\(", re.MULTILINE)
COMMENT = re.compile(r"//[^\n]*|/\*.*?\*/", re.DOTALL)
# What stands for a stage in names of functions and in marks, where it is not the name that the judges know.
STAGES = {"vs": "vertex", "gs": "geometry", "ps": "fragment", "fs": "fragment", "pixel": "fragment"}


def entry_points(text, stage):
    """The functions of a file that a host would ask for, with their stages. `stage` is that of a function `main` without a mark."""
    code = COMMENT.sub("", text)
    found = {name: STAGES.get(stage, stage) for stage, name in MARKED.findall(code)}
    for name in COMPUTE.findall(code):
        found.setdefault(name, "compute")
    if not found and stage:
        found = {name: STAGES.get(name[:2], stage) for name in MAIN.findall(code)}
    return found.items()


def programs(collection, root, folder):
    """Every program of a collection: the path of the file, the entry point, its stage and the options.

    A collection whose host puts text in front of each file gets a file in `folder` that does the same.
    """
    top = root / collection["repository"] / collection.get("below", "")
    options = [w.replace("{root}", str(root)) for w in collection["options"]]
    found = []
    for path in sorted(top.rglob("*")):
        named = re.search(collection["files"], path.name)
        if not named or not path.is_file():
            continue
        defines = {}
        for part, more in collection.get("defines", {}).items():
            if part in path.relative_to(top).as_posix():
                defines.update(more)
        stage = collection.get("stages", {}).get(named.groups()[0] if named.groups() else None)
        text = path.read_text(errors="replace")
        if prelude := collection.get("prelude"):
            path = folder / path.relative_to(top).as_posix().replace("/", "-")
            path.write_text("\n".join([*prelude, "#line 1", text]))
        for entry, stage in entry_points(text, stage):
            found.append((path, entry, stage, options + [f"-D{k}={v}" for k, v in defines.items()]))
    return found


def revisions(collection):
    return {collection["repository"]: collection["revision"], **collection.get("needs", {})}


def fetch(collection, root, part=""):
    """Gets the repositories that are not there yet, each at its revision and without its history. `part` is a folder that is enough."""
    for repository, revision in revisions(collection).items():
        folder = root / repository
        if folder.exists():
            continue
        folder.mkdir(parents=True)
        calls = [["init", "-q"], ["remote", "add", "origin", f"https://{repository}"]]
        calls += [["sparse-checkout", "set", part]] if part else []
        calls += [["fetch", "-q", "--depth", "1", *(["--filter=blob:none"] if part else []), "origin", revision]]
        for words in [*calls, ["checkout", "-q", "FETCH_HEAD"]]:
            subprocess.run(["git", "-C", str(folder), *words], check=True)


def check_revisions(collection, root):
    for repository, revision in revisions(collection).items():
        found = validate.run(["git", "-C", str(root / repository), "rev-parse", "HEAD"])[1].strip()
        if found != revision:
            sys.exit(f"{root / repository} has to be at {revision}, but is at {found}")


def first_error(text):
    lines = [l for l in text.splitlines() if re.match(r"(fatal )?error", l)] or text.splitlines() or [""]
    # slag says for each file that it was not checked because of another one. The mistake is in the other one.
    return next((l for l in lines if "this file was not checked" not in l), lines[0]).strip()[:300]


def compile_one(compiler, program, target, out):
    """Compiles one program and lets the validator judge the code. Gives a state and what explains it."""
    path, entry, stage, options = program
    command = [compiler, str(path), *options, "-target", target, "-entry", entry, "-stage", stage]
    code, layout = out.with_suffix("." + validate.TARGETS[target][0]), out.with_suffix(".json")
    for old in (code, layout):
        old.unlink(missing_ok=True)
    try:
        status, text = validate.run(command + ["-o", str(code), "-reflection-json", str(layout)])
    except subprocess.TimeoutExpired:
        return "refused", "it takes too long"
    out.with_suffix(".log").write_text(text)
    if status == 77:
        return "unsupported", first_error(text)
    if status != 0 or not code.exists():
        return "refused", first_error(text) or f"exit code {status}"
    judges = validate.judges_of(target)
    if judges:
        status, text = validate.judged(judges, code, entry, stage)
        if status != 0:
            return "invalid", " ".join(text.split())[:300]
    return "fine", ""


def difference(a, b, path=""):
    """The first place at which two descriptions differ, or nothing."""
    if isinstance(a, dict) and isinstance(b, dict):
        for key in [*a, *(k for k in b if k not in a)]:
            if (key in a) != (key in b):
                return f"{path}.{key} is only {'in slag' if key in a else 'upstream'}"
            if found := difference(a[key], b[key], f"{path}.{key}"):
                return found
        return None
    if isinstance(a, list) and isinstance(b, list):
        if len(a) != len(b):
            return f"{path} has {len(a)} instead of {len(b)} parts"
        return next((d for x, y in zip(a, b) if (d := difference(x, y, path + "[]"))), None)
    return None if a == b and type(a) is type(b) else f"{path} is {a} instead of {b}"


def without_places(layout):
    """A description that says neither where the data of a buffer is nor how much there is."""
    is_data = lambda x: isinstance(x, dict) and x.get("kind") == "uniform"
    if isinstance(layout, list):
        return [without_places(x) for x in layout if not is_data(x)]
    if not isinstance(layout, dict):
        return layout
    return {k: without_places(v) for k, v in layout.items() if not (k == "binding" and is_data(v))}


def without_more_texts(ours, theirs):
    """Both descriptions without the texts that say nothing about the program.

    Those that only slag lists are in code that nobody reaches.
    Those that only upstream lists for every file of GLSL are names of extensions and messages in its library.
    """
    known, own = theirs.get("hashedStrings", {}), ours.get("hashedStrings", {})
    kept = {k: v for k, v in known.items() if k in own or not k.startswith(("GL_", "GLSL: "))}
    result = []
    for whole, texts in (ours, {k: v for k, v in own.items() if k in known}), (theirs, kept):
        rest = {k: v for k, v in whole.items() if k != "hashedStrings"}
        result.append({**rest, "hashedStrings": texts} if texts else rest)
    return result


def compare(job):
    args, version, program, target = job
    path, entry, stage, options = program
    # What another judge has said about upstream's code would not compare with what this one says about slag's.
    judge = [*(word for command in validate.judges_of(target) for word in command), JUDGING]
    key = hashlib.sha256("\0".join([version, str(path), entry, stage, target, *options, *judge]).encode()).hexdigest()
    out = args.out / f"{path.name.split('.')[0]}-{entry}-{key[:12]}-{target}"
    theirs, ours = out.with_name(out.name + "-upstream"), out.with_name(out.name + "-slag")
    known = theirs.with_suffix(".state")
    if not known.exists():
        known.write_text("\n".join(compile_one(args.slangc, program, target, theirs)))
    upstream, _, why = known.read_text().partition("\n")
    slag, message = compile_one(args.slagc, program, target, ours)
    if slag == upstream == "fine":
        read = [json.loads(p.with_suffix(".json").read_text()) for p in (ours, theirs)]
        # Upstream's code follows this attribute, but its description leaves it out.
        if "vk::offset" in path.read_text(errors="replace"):
            read = [without_places(r) for r in read]
        read = without_more_texts(*read)
        if found := difference(*read):
            slag, message = "another layout", found
    return target, path.name, entry, stage, slag, message, upstream, why


def main():
    names = sorted(p.stem for p in FOLDER.glob("*.json"))
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--root", type=pathlib.Path, required=True)
    parser.add_argument("--slangc", required=True)
    parser.add_argument("--slagc", default=os.environ.get("SLAGC", str(validate.ROOT / "target/release/slagc")))
    parser.add_argument("--out", type=pathlib.Path, required=True)
    parser.add_argument("--target", action="append", choices=list(validate.TARGETS))
    parser.add_argument("--jobs", type=int, default=os.cpu_count())
    parser.add_argument("collections", nargs="*", metavar="COLLECTION", help=", ".join(names))
    args = parser.parse_args()
    validate.use_compiler(args.slangc)
    version = validate.run([args.slangc, "-v"])[1].strip()
    targets = args.target or ["spirv", "metal", "wgsl"]
    has_failed = False
    top = args.out
    for name in args.collections or names:
        collection = json.loads((FOLDER / f"{name}.json").read_text())
        check_revisions(collection, args.root)
        args.out = top / name
        args.out.mkdir(parents=True, exist_ok=True)
        jobs = [(args, version, p, t) for t in targets for p in programs(collection, args.root, args.out)]
        with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
            results = list(pool.map(compare, jobs))
        (args.out / "results.tsv").write_text("".join("\t".join(r) + "\n" for r in results))
        for target in targets:
            print(f"{name} {target} ({validate.named(validate.judges_of(target))})")
            for state in ("fine", "invalid", "refused"):
                counts = collections.Counter(r[4] for r in results if r[0] == target and r[6] == state)
                if counts:
                    print(f"  {state} upstream: " + ", ".join(f"{n} {s}" for s, n in counts.most_common()))
        failed = [r for r in results if r[6] == "fine" and r[4] != "fine"]
        for (state, message), n in collections.Counter((r[4], r[5]) for r in failed).most_common(20):
            print(f"  {n:4} {state}: {message}")
        has_failed |= bool(failed)
    sys.exit(1 if has_failed else 0)


if __name__ == "__main__":
    main()
