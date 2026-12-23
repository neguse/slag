"""Compiles shaders for every target and lets the validators of the platforms judge the code.

    python3 tools/validate.py [--slagc <path>] [--keep <folder>] [<file.slang> ...]

Without files it takes the shaders of `crates/slag/tests/targets`.
The entry points are those with `[shader("...")]`.
A validator that this machine does not have is left out, which the summary says.
Without the Metal toolchain, build `tools/metal-check.m` and put it on the path.
The exit code is 1 when a shader does not compile or a validator rejects its code.
"""

import argparse
import concurrent.futures
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent

# For each target the ending of its files, and the commands that judge one file. The first one that exists is used.
TARGETS = {
    "spirv": ("spv", [["spirv-val", "--target-env", "vulkan1.3"]]),
    "metal": ("metal", [["metal-check"], ["xcrun", "metal", "-fsyntax-only"]]),
    "wgsl": ("wgsl", [["naga"], ["tint", "--format", "none"]]),
    "glsl": ("glsl", [["glslangValidator", "-V", "--target-env", "vulkan1.3", "-o", os.devnull]]),
    "hlsl": ("hlsl", [["dxc", "-T", "lib_6_6", "-Fo", os.devnull]]),
}


def run(command):
    done = subprocess.run(command, capture_output=True, text=True, timeout=60)
    return done.returncode, done.stdout + done.stderr


def judged(command, out):
    """naga wants shaders to switch arrays of resources on. The other compilers of WGSL do not know that word, so the code does not have it."""
    if command[0] == "naga":
        text = out.read_text()
        if "binding_array<" in text:
            out = out.with_suffix(".naga.wgsl")
            out.write_text("enable wgpu_binding_array;\n" + text)
    return run(command + [str(out)])


def available(command):
    """`xcrun` exists without the compiler that it would start."""
    if not shutil.which(command[0]):
        return False
    return command[0] != "xcrun" or run(["xcrun", "--find", command[1]])[0] == 0


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--slagc", default=str(ROOT / "target/release/slagc"))
    parser.add_argument("--keep", help="a folder for the generated files")
    parser.add_argument("files", nargs="*")
    args = parser.parse_args()
    files = args.files or sorted(map(str, ROOT.glob("crates/slag/tests/targets/*.slang")))
    judges = {t: next((c for c in commands if available(c)), None) for t, (_, commands) in TARGETS.items()}
    folder = pathlib.Path(args.keep or tempfile.mkdtemp(prefix="slag-validate-"))
    folder.mkdir(parents=True, exist_ok=True)

    def check(job):
        number, file, target = job
        ending, _ = TARGETS[target]
        out = folder / f"{number}-{pathlib.Path(file).stem}.{ending}"
        code, text = run([args.slagc, file, "-target", target, "-o", str(out)])
        if code != 0:
            return target, "not compiled", file, text
        if judges[target] is None:
            return target, "not judged", file, ""
        code, text = judged(judges[target], out)
        return target, "accepted" if code == 0 else "rejected", file, text

    jobs = [(n, f, t) for n, f in enumerate(files) for t in TARGETS]
    with concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:
        results = list(pool.map(check, jobs))
    bad = [r for r in results if r[1] in ("not compiled", "rejected")]
    for target, state, file, text in bad:
        print(f"{file}: {state} for {target}\n{text}")
    for target, judge in judges.items():
        states = [r[1] for r in results if r[0] == target]
        counts = ", ".join(f"{states.count(s)} {s}" for s in sorted(set(states)))
        print(f"{target:6} {counts} ({judge[0] if judge else 'no validator here'})")
    if not args.keep:
        shutil.rmtree(folder)
    sys.exit(1 if bad else 0)


main()
