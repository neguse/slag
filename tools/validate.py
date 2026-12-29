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

# For each target the ending of its files, and the commands that judge one file. Of WGSL's, all that exist are used, and otherwise the first one.
# Programs may ask for scalar layouts, for sizes of groups that are chosen later and for numbers with 16 bits. A host has to switch these on.
TARGETS = {
    "spirv": ("spv", [["spirv-val", "--target-env", "vulkan1.4", "--scalar-block-layout", "--allow-localsizeid"]]),
    "metal": ("metal", [["metal-check"], ["xcrun", "metal", "-fsyntax-only"]]),
    # Tint only checks a shader completely when it has something to write.
    "wgsl": ("wgsl", [["naga"], ["tint", "--format", "wgsl", "-o", os.devnull]]),
    "glsl": ("glsl", [["glslangValidator", "-V", "--target-env", "vulkan1.3", "--spirv-val", "-S", "{ending}", "-o", os.devnull]]),
    "hlsl": ("hlsl", [["dxc", "-T", "{profile}", "-enable-16bit-types", "-Fo", os.devnull]]),
    "dxil": ("dxil", [["dxv"]]),
}
# DXC knows nothing before shader model 6.0. The compiler from that time is only on Windows.
OLD_HLSL = "hlsl-5"
FXC = ["fxc", "/nologo", "/T", "{profile}", "/E", "{entry}", "/Fo", os.devnull]
# A library holds all entry points of a file. Only the profile of a stage makes DXC check what goes in and out of an entry point.
PROFILES = {"vertex": "vs", "hull": "hs", "domain": "ds", "geometry": "gs", "fragment": "ps", "compute": "cs", "mesh": "ms", "amplification": "as"}
# Every device of today has shader model 6.6. These names are only in later ones, and the last one that fits counts.
LATER = [
    ("_6_8", r"\[NodeLaunch\(|SV_Start(?:Vertex|Instance)Location"),
    ("_6_9", r"dx::|OPACITY_MICROMAPS|RWTexture2DMS|vector<\w+, (?:[5-9]|\d\d+)>|SampleCmp(?:Bias|Grad|Level)\("),
    ("_6_10", r"dx/linalg\.h|DebugBreak\(\)"),
]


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
def judges_of(target):
    """The commands for a target that this machine has."""
    found = [c for c in TARGETS[target][1] if available(c)]
    return found if target == "wgsl" else found[:1]


# What every shader of a stage says in GLSL, even when it does nothing. The other stages have nothing to say.
LAYOUTS = {
    "compute": "layout(local_size_x = 1) in;",
    "fragment": "",
    "hull": "layout(vertices = 1) out;",
    "domain": "layout(triangles) in;",
    "geometry": "layout(triangles) in; layout(points, max_vertices = 1) out;",
    "mesh": "layout(local_size_x = 1) in; layout(triangles, max_vertices = 3, max_primitives = 1) out;",
    "amplification": "layout(local_size_x = 1) in;",
}


def judged(commands, out, entry="", stage="", version="_6_6"):
    """Whether the commands accept a file, as an exit code and what they say. A file without an entry point is a library."""
    if out.suffix == ".wgsl":
        # naga lacks parts of the language, and does not know all of its rules. Tint knows these, and lacks what only naga has.
        answers = [judged_as(c, out, entry, stage, "") for c in commands]
        known = [(code, said) for code, said in answers if code == 0 or not unknown_extension(said)]
        return next((a for a in known if a[0] != 0), (known or answers)[0])
    (command,) = commands
    if entry:
        return judged_as(command, out, entry, stage, version)
    if out.suffix == ".hlsl":
        # Some functions fit only into the libraries that a program links before Direct3D sees them.
        code, said = judged_as(command, out, "", "", "_6_6")
        return judged_as(command, out, "", "", "_6_x") if code != 0 else (code, said)
    if out.suffix == ".glsl":
        # glslang reads only whole shaders. The functions have to fit into one, and nothing in the file says which.
        first = None
        for stage in dict.fromkeys([*LAYOUTS, *STAGES.values()]):
            whole = out.with_suffix(f".{stage}.glsl")
            whole.write_text(f"{out.read_text()}\n{LAYOUTS.get(stage, '')}\nvoid main() {{}}\n")
            code, said = judged_as(command, whole, "main", stage, "")
            if code == 0:
                return code, said
            first = first or (code, said)
        return first
    return judged_as(command, out, "", "", "")


def judged_as(command, out, entry, stage, version):
    """The same for one stage and one version."""
    text = "" if out.suffix in (".spv", ".dxil") else out.read_text()
    if version != "_6_x":
        version = next((v for v, names in reversed(LATER) if re.search(names, text)), version)
    profile = PROFILES.get(stage, "lib") + version
    ending = next((e[1:] for e, s in STAGES.items() if s == stage), "")
    command = [w.format(entry=entry, stage=stage, ending=ending, out=out, profile=profile) for w in command]
    if command[0] == "dxc" and not profile.startswith("lib"):
        command += ["-E", entry]
    # DXC has these only for Vulkan.
    if command[0] == "dxc" and re.search(r"\bSubpassInput|\bprintf\(", text):
        command += ["-spirv"]
    # naga wants shaders to switch arrays of resources on. The other compilers of WGSL do not know that word, so the code does not have it.
    if command[0] == "naga" and "binding_array<" in text:
        out = out.with_suffix(".naga.wgsl")
        out.write_text("enable wgpu_binding_array;\n" + text)
    return run(command + [str(out)])


LACKS = re.compile(
    r"extension not supported: \w+"
    r"|the `\w+` (?:enable|language).extension is not .*supported"
    # naga stores only into textures that a shader declares, and not into those that a function takes.
    r"|Image store parameters are invalid\W+Not a global variable"
    # The arrays of resources that wgpu has. Tint only knows those of textures, with a length.
    r"|binding_array element type must be a sampled texture type|'binding_array' requires 2 template arguments"
)


def named(commands):
    """The names of the programs, for people."""
    return " and ".join(c[0] for c in commands) or "no validator here"


def unknown_extension(text):
    """What a validator lacks to judge a shader, if it says so."""
    found = LACKS.search(re.sub(r"\x1b\[[\d;]*m", "", text))
    return " ".join(found[0].split()) if found else ""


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
    judges = {t: judges_of(t) for t in TARGETS} | {OLD_HLSL: [FXC] if available(FXC) else []}
    folder = pathlib.Path(args.keep or tempfile.mkdtemp(prefix="slag-validate-"))
    folder.mkdir(parents=True, exist_ok=True)

    def targets(file):
        named = pathlib.Path(file).read_text().split("\n")[0].partition("// targets: ")[2].split()
        return [t for t in TARGETS if not named or any(n.partition("-")[0] == t for n in named)]

    def version(file, target):
        """The version that a shader asks for, as the end of a profile."""
        model = re.match(rf"// targets:.* {target}-(\d+)\.(\d+)\b", pathlib.Path(file).read_text())
        return "_{}_{}".format(*model.groups()) if model else ""

    def options(file, target):
        text = pathlib.Path(file).read_text()
        named = (text.split("\n") + [""])[1].partition("// capabilities: ")[2].split()
        experimental = ["-experimental-feature"] if re.search(r"import (slang|experimental)\.", text) else []
        kind = {"metal": "metallib", "spirv": "spirv"}.get(target, "sm")
        profile = ["-profile", kind + version(file, target)] if version(file, target) else []
        return experimental + profile + [word for name in named for word in ("-capability", name)]

    def check(job):
        number, (file, target, (chosen, entries)) = job
        ending, _ = TARGETS[target]
        out = folder / f"{number}-{pathlib.Path(file).stem}.{ending}"
        code, text = run([args.slagc, file, "-target", target, *chosen, *options(file, target), "-o", str(out)])
        # A newer version than the one that every device has is found by what the code uses.
        model = "_6_6"
        if target == "hlsl" and version(file, target).startswith("_5_"):
            target, model = OLD_HLSL, version(file, target)
        if code != 0:
            return target, "not compiled", file, text
        if not judges[target]:
            return target, "not judged", file, ""
        for stage, entry in entries or [("", "")]:
            code, text = judged(judges[target], out, entry, stage, model)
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
    for target, commands in judges.items():
        states = [r[1] for r in results if r[0] == target]
        if not states:
            continue
        counts = ", ".join(f"{states.count(s)} {s}" for s in sorted(set(states)))
        print(f"{target:6} {counts} ({named(commands)})")
    if not args.keep:
        shutil.rmtree(folder)
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
