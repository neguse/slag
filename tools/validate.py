"""Compiles shaders for every target and lets the validators of the platforms judge the code.

    python3 tools/validate.py [--slagc <path>] [--slangc <path>] [--keep <folder>] [<file.slang> ...]

Without files it takes the shaders of `crates/slag/tests/targets` and `crates/slag/tests/pointers`.
The entry points are those with `[shader("...")]`.
A first line `// targets: spirv metal-3.2 hlsl-6.10` names the targets that have what a shader uses, some with a version.
A second line `// capabilities: spvDescriptorHeapEXT` names what the targets have besides their versions.
A validator that this machine does not have is left out, and so is a shader with an extension that the validator does not know. The summary says so.
Upstream's compiler, given with `--slangc`, can take the place of the one for GLSL.
`tools/upstream/validators.py` gets most of the others.
Without the Metal toolchain, build `tools/metal-check.m` and put it on the path.
The exit code is 1 when a shader does not compile or a validator rejects its code.
"""

import argparse
import concurrent.futures
import functools
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent

# For each target the ending of its files, and the commands that judge one file. The first one that exists is used.
# Programs may ask for scalar layouts, for sizes of groups that are chosen later and for numbers with 16 bits. A host has to switch these on.
TARGETS = {
    "spirv": ("spv", [["spirv-val", "--target-env", "vulkan1.4", "--scalar-block-layout", "--allow-localsizeid"]]),
    "metal": ("metal", [["metal-check"], ["xcrun", "metal", "-fsyntax-only"]]),
    "wgsl": ("wgsl", [["naga"], ["tint", "--format", "none"]]),
    "glsl": ("glsl", [["glslangValidator", "-V", "--target-env", "vulkan1.3", "-S", "{ending}", "-o", os.devnull]]),
    "hlsl": ("hlsl", [["dxc", "-T", "{profile}", "-enable-16bit-types", "-Fo", os.devnull]]),
    "dxil": ("dxil", [["dxv"]]),
}
# A library holds all entry points of a file. Only the profile of a stage makes DXC check what goes in and out of an entry point.
PROFILES = {"vertex": "vs", "hull": "hs", "domain": "ds", "geometry": "gs", "fragment": "ps", "compute": "cs", "mesh": "ms", "amplification": "as"}


# What stands before the name of an entry point: the stage, other attributes and the type of the result.
ENTRY = re.compile(r'\[shader\("(\w+)"\)\](?:\s*\[[^\]]*\]+)*\s*[\w<>:,.]+\s+(\w+)\s*\(')


# A file of GLSL has one entry point, whose stage its ending tells.
STAGES = {
    ".vert": "vertex",
    ".tesc": "hull",
    ".tese": "domain",
    ".geom": "geometry",
    ".frag": "fragment",
    ".comp": "compute",
    ".mesh": "mesh",
    ".task": "amplification",
    ".rgen": "raygeneration",
    ".rchit": "closesthit",
    ".rahit": "anyhit",
    ".rint": "intersection",
    ".rmiss": "miss",
    ".rcall": "callable",
}
# What the files with shaders end in. The code for the targets lies beside them.
SOURCES = (".slang", *STAGES)


def programs(file, target):
    """The options that choose entry points, and these as pairs of stage and name, for each program that a file gives."""
    file = pathlib.Path(file)
    if file.suffix in STAGES:
        return [([], [(STAGES[file.suffix], "main")])]
    # A stage with two names has only one here.
    entries = [("fragment" if stage == "pixel" else stage, name) for stage, name in ENTRY.findall(file.read_text())]
    if not entries:
        if re.search(r"^export .*\(", file.read_text(), re.M):
            # Only a library has the functions that others call.
            return [(["-whole-program"], [])]
        sys.exit(f'{file}: no function has `[shader("…")]`, so nothing would be checked')
    # Programs of these languages have only one.
    if target in ("dxil", "glsl"):
        return [(["-stage", stage, "-entry", entry], [(stage, entry)]) for stage, entry in entries]
    return [([], entries)]


def run(command):
    done = subprocess.run(command, capture_output=True, text=True, errors="replace", timeout=120)
    return done.returncode, done.stdout + done.stderr


# How upstream's compiler reads generated code, where the compiler of the platform is missing. It has to know the entry point.
UPSTREAM = {
    "glsl": "-pass-through glslang -emit-spirv-via-glsl -profile glsl_460+spirv_1_4 -target spirv -entry main -stage {stage} -o {out}.spv",
    "hlsl": "-lang hlsl -target spirv -entry {entry} -stage {stage} -o {out}.spv",
}


def use_compiler(slangc):
    """Lets upstream's compiler judge the languages that it can read, after the compilers of the platforms."""
    for target, options in UPSTREAM.items():
        TARGETS[target][1].append([slangc, *options.split()])


@functools.cache
def judge_of(target):
    """The first command for a target that this machine has."""
    return next((c for c in TARGETS[target][1] if available(c)), None)


def judged(command, out, entry="", stage=""):
    """Whether a command accepts a file, as an exit code and what it says."""
    # glslang reads only whole shaders, so the functions of a library get an entry point that does nothing.
    if out.suffix == ".glsl" and not entry:
        whole = out.with_suffix(".whole.glsl")
        whole.write_text(out.read_text() + "\nlayout(local_size_x = 1) in;\nvoid main() {}\n")
        out, entry, stage = whole, "main", "compute"
    # Every device of today has the older version. Hit objects, micromaps, long vectors, writes to single samples and some comparisons are only in the newer one.
    new = r"dx::|OPACITY_MICROMAPS|RWTexture2DMS|vector<\w+, (?:[5-9]|\d\d+)>|SampleCmp(?:Bias|Grad|Level)\("
    is_new = command[0] == "dxc" and re.search(new, out.read_text())
    version = "_6_9" if is_new else "_6_6"
    if "[NodeLaunch(" in out.read_text(errors="replace"):
        version = "_6_8"
    if (is_new and "dx/linalg.h" in out.read_text()) or "DebugBreak()" in out.read_text(errors="replace"):
        version = "_6_10"
    profile = PROFILES.get(stage, "lib") + version
    ending = next((e[1:] for e, s in STAGES.items() if s == stage), "")
    command = [w.format(entry=entry, stage=stage, ending=ending, out=out, profile=profile) for w in command]
    if command[0] == "dxc" and not profile.startswith("lib"):
        command += ["-E", entry]
    # DXC has these only for Vulkan.
    if command[0] == "dxc" and re.search(r"\bSubpassInput|\bprintf\(", out.read_text()):
        command += ["-spirv"]
    # naga wants shaders to switch arrays of resources on. The other compilers of WGSL do not know that word, so the code does not have it.
    if command[0] == "naga":
        text = out.read_text()
        if "binding_array<" in text:
            out = out.with_suffix(".naga.wgsl")
            out.write_text("enable wgpu_binding_array;\n" + text)
    return run(command + [str(out)])


def unknown_extension(text):
    """What a validator lacks to judge a shader, if it says so."""
    found = re.search(r"extension not supported: \w+|the `\w+` enable.extension is not .*supported", text)
    return found[0] if found else ""


def available(command):
    """`xcrun` exists, and even finds the compiler of Metal, where only a stand-in for it is installed."""
    if not shutil.which(command[0]):
        return False
    return command[0] != "xcrun" or run([*command[:2], "--version"])[0] == 0


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--slagc", default=str(ROOT / "target/release/slagc"))
    parser.add_argument("--slangc", help="upstream's compiler")
    parser.add_argument("--keep", help="a folder for the generated files")
    parser.add_argument("files", nargs="*")
    args = parser.parse_args()
    if args.slangc:
        use_compiler(args.slangc)
    known = [f for folder in ("targets", "pointers") for f in (ROOT / "crates/slag/tests" / folder).iterdir()]
    files = args.files or sorted(str(f) for f in known if f.suffix in SOURCES)
    judges = {t: judge_of(t) for t in TARGETS}
    folder = pathlib.Path(args.keep or tempfile.mkdtemp(prefix="slag-validate-"))
    folder.mkdir(parents=True, exist_ok=True)

    def targets(file):
        named = pathlib.Path(file).read_text().split("\n")[0].partition("// targets: ")[2].split()
        return [t for t in TARGETS if not named or any(n.partition("-")[0] == t for n in named)]

    def options(file, target):
        text = pathlib.Path(file).read_text()
        named = (text.split("\n") + [""])[1].partition("// capabilities: ")[2].split()
        experimental = ["-experimental-feature"] if re.search(r"import (slang|experimental)\.", text) else []
        model = re.match(rf"// targets:.* {target}-(\d+)\.(\d+)\b", text)
        kind = {"metal": "metallib", "spirv": "spirv"}.get(target, "sm")
        profile = ["-profile", "{}_{}_{}".format(kind, *model.groups())] if model else []
        return experimental + profile + [word for name in named for word in ("-capability", name)]

    def check(job):
        number, (file, target, (chosen, entries)) = job
        ending, _ = TARGETS[target]
        out = folder / f"{number}-{pathlib.Path(file).stem}.{ending}"
        code, text = run([args.slagc, file, "-target", target, *chosen, *options(file, target), "-o", str(out)])
        if code != 0:
            return target, "not compiled", file, text
        if judges[target] is None:
            return target, "not judged", file, ""
        for stage, entry in entries or [("", "")]:
            code, text = judged(judges[target], out, entry, stage)
            if code != 0 and unknown_extension(text):
                return target, "not judged", f"{file} {entry}", unknown_extension(text)
            if code != 0:
                return target, "rejected", f"{file} {entry}", text
        return target, "accepted", file, ""

    jobs = list(enumerate((f, t, p) for f in files for t in targets(f) for p in programs(f, t)))
    with concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:
        results = list(pool.map(check, jobs))
    bad = [r for r in results if r[1] in ("not compiled", "rejected")]
    for target, state, file, text in results:
        if text:
            print(f"{file}: {state} for {target}\n{text}")
    for target, judge in judges.items():
        states = [r[1] for r in results if r[0] == target]
        counts = ", ".join(f"{states.count(s)} {s}" for s in sorted(set(states)))
        print(f"{target:6} {counts} ({judge[0] if judge else 'no validator here'})")
    if not args.keep:
        shutil.rmtree(folder)
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
