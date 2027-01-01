#!/usr/bin/env python3
"""Checks everything that this machine can check, from the format of the code to upstream's tests on the GPU.

    python3 tools/check.py [--no-fetch | --fetch-only] [--without <part>,...] [<step> ...]

GitHub runs all of them but `cost` for every new commit, on the machines of `.github/workflows/check.yml`, and a change goes to `master` when they have passed there.
What those machines cannot judge runs for `master` itself, which `tools/follow.py` does.
Without names it takes all steps:

{steps}

Before them, `get …` fetches upstream at the pinned revision and builds the validators, which takes some minutes the first time.
All of it stays in `target/upstream`, and later calls use it again.
With `--fetch-only`, it stops after that.
The variables in the table `PARTS` name parts that lie elsewhere, and what cannot be fetched is looked for on the path.
With `--without`, it does as if the machine did not have the parts with these names.
What the machine lacks is listed at the end with what nobody has checked because of it, and is no failure.
The output of each step is in `target/check`.
The exit code is 1 when a step fails.
"""

import argparse
import dataclasses
import json
import os
import pathlib
import platform
import re
import shutil
import subprocess
import sys
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
TOOLS = ROOT / "tools"
NAGA = "31.0.1"
IS_MAC = platform.system() == "Darwin"
IS_WINDOWS = platform.system() == "Windows"
LIBRARY = ".dylib" if IS_MAC else ".so"
EXE = ".exe" if IS_WINDOWS else ""
# Microsoft publishes the compiler of DirectX for these, but not for macOS.
HAS_DXC = (platform.system(), platform.machine()) in [("Linux", "x86_64"), ("Windows", "AMD64")]
# The compilers of Visual Studio and of LLVM take the same options. The first one is only there in the command prompt of Visual Studio.
CL = shutil.which("cl") or shutil.which("clang-cl")
# The SDK of Windows does not put its programs on the path.
FXC = max(pathlib.Path("C:/Program Files (x86)/Windows Kits/10/bin").glob("10.*/x64/fxc.exe"), default="")


@dataclasses.dataclass(frozen=True)
class Part:
    """Something from outside. The tests and the judge find it by its variable."""

    # Where it lies in the folder for upstream.
    place: str
    # What nobody checks without it.
    lost: str
    # What it is called on the path, if it is a program.
    program: str = ""
    # The options that belong to the command.
    options: str = ""


PARTS = {
    "SLANG_SOURCE": Part("slang", "upstream's tests"),
    "SLANG_SPEC": Part("spec", "the examples of the specification"),
    "SLANG_BIN": Part("release/bin", "whether our reading of upstream's tests also holds for upstream itself"),
    "SLAG_UPSTREAM_LIBRARY": Part("library", "whether the library declares what upstream's does"),
    "SLAG_UPSTREAM_MODULES": Part("slang/source/standard-modules", "whether upstream's standard modules can be read"),
    "SPIRV_DEBUG": Part("debugger/spirv-debug", "what a debugger shows of SPIR-V", "spirv-debug"),
    "SLAG_SPIRV_VAL": Part("validators/bin/spirv-val", "whether SPIR-V is valid", "spirv-val"),
    "SLAG_CHECK_GLSL": Part(
        "validators/bin/glslangValidator",
        "whether GLSL is valid",
        "glslangValidator",
        f"-V --target-env vulkan1.3 -o {os.devnull}",
    ),
    "SLAG_CHECK_WGSL": Part(f"naga-{NAGA}/bin/naga", "whether WGSL is valid", "naga"),
    "TINT": Part("tint/tint", "whether browsers accept the code for WebGPU. Google builds Tint for some machines only", "tint"),
    "SLAG_DXC": Part(
        "validators/bin/dxc",
        "whether HLSL and DXIL are valid. Where no release of `dxc` runs, it has to be built, with `dxv` beside it",
        "dxc",
    ),
    "FXC": Part(str(FXC), "whether HLSL for versions before 6.0 is valid. It comes with the SDK of Windows", "fxc"),
    "SLAG_CHECK_METAL": Part("metal/metal-check", "whether MSL is valid. Only macOS can tell", "metal-check"),
    "METAL_RUN": Part("metal/metal-run", "what MSL computes on a GPU. Only macOS can run it", "metal-run"),
    "VULKAN_RUN": Part("drivers/vulkan-run", "what SPIR-V computes", "vulkan-run"),
    "VULKAN_DRIVER": Part(
        f"drivers/swiftshader{LIBRARY}", "what SPIR-V computes on a driver that reads it as it is. Any driver can be named"
    ),
    "LAVAPIPE": Part(
        f"/usr/lib/{platform.machine()}-linux-gnu/libvulkan_lvp.so",
        "what SPIR-V computes with the features that SwiftShader lacks. Linux gets the driver with the package `mesa-vulkan-drivers`",
    ),
    "MOLTENVK": Part(
        "drivers/moltenvk.dylib", "what SPIR-V computes on Apple's devices, which translate it. Only macOS can run it"
    ),
    "DIRECT3D_RUN": Part(
        "direct3d/d3d12-run" if IS_WINDOWS else "vkd3d/d3d12-run",
        "what DXIL computes. Windows has Direct3D 12, and vkd3d stands in for it on macOS",
        "d3d12-run",
    ),
    "thumbv7em-none-eabi": Part("", "whether the library builds without a standard library. `rustup target add` gets it"),
    "wasm32-wasip1": Part("", "whether a machine with 32 bits gives the same. `rustup target add` gets it"),
    "wasm32-unknown-unknown": Part("", "whether the library runs in WebAssembly. `rustup target add` gets it"),
    "node": Part("", "whether the library runs in WebAssembly", "node"),
    "aarch64-apple-ios": Part("", "whether applications for iOS can use the library. `rustup target add` gets it, and only macOS can tell"),
    "aarch64-apple-ios-sim": Part("", "whether the library runs on iOS. `rustup target add` gets it, and only macOS has the simulator"),
    "aarch64-linux-android": Part("", "whether the library builds for Android. `rustup target add` gets it"),
    "x86_64-linux-android": Part("", "whether Android loads the library. `rustup target add` gets it, and only Linux can tell"),
    "ANDROID_RUNTIME": Part("android", "whether Android loads the library. Only Linux can run Android's own loader"),
    "ANDROID_NDK_HOME": Part("", "whether applications for Android can use the library. The folder of Google's NDK is needed"),
    "x86_64-pc-windows-msvc": Part("", "whether everything builds for Windows. `rustup target add` gets it"),
}
# The judge takes these together as one list in the first variable.
DRIVERS = ("VULKAN_DRIVER", "LAVAPIPE", "MOLTENVK")
VALIDATORS = ("SLAG_SPIRV_VAL", "SLAG_CHECK_GLSL", "SLAG_CHECK_WGSL", "SLAG_DXC", "SLAG_CHECK_METAL")


@dataclasses.dataclass(frozen=True)
class Step:
    name: str
    what: str
    # Their words are split at spaces before `{target}` becomes the folder that cargo writes to, and `{python}` this Python.
    commands: list
    # It cannot run without these.
    needs: tuple = ()
    # It checks less without these.
    uses: tuple = ()


def judge(what, jobs=os.cpu_count()):
    """A command that judges upstream's tests, or those of them that the words name."""
    return f"{{target}}/release/slag-conformance {what} --slagc {{target}}/release/slagc --work {{target}}/conformance --jobs {jobs}"


# The crates from `slag` down, whose tests need no threads and no other programs.
CRATES = ["", *"-emit -interp -passes -layout -expand -library -lower -sema -image -ir -syntax -base".split()]
PORTABLE = " ".join(f"-p slag{name}" for name in CRATES)
FOR_WASI = "--config tools/wasi.toml --release --target wasm32-wasip1"
STEPS = [
    Step("format", "the format of the code", ["cargo fmt --all --check"]),
    Step(
        "clippy",
        "the rules of the repository and of Clippy",
        [
            "cargo clippy --workspace --all-targets -- -D warnings",
            # With the others, it always gets the language server.
            "cargo clippy -p slag-wasm --no-default-features -- -D warnings",
        ],
    ),
    Step(
        "tests",
        "all tests, with the validators, with upstream's own answers and on the GPU",
        ["cargo test --workspace --no-run", "cargo test --workspace --no-fail-fast"],
        uses=(*VALIDATORS, "SLANG_BIN", "METAL_RUN", "VULKAN_RUN", *DRIVERS),
    ),
    Step(
        "stack",
        "deeply nested programs on a stack as small as that of a thread on iOS, with both ways to optimize",
        ["cargo test --release -p slag --test deep", "cargo test --profile embed -p slag --test deep"],
    ),
    Step(
        "wasm",
        "the tests in WebAssembly, where an address has 32 bits and the stack is small too",
        [
            # It leaves a file, which the same test compares there.
            "cargo test -p slag --test known_modules",
            f"cargo test {FOR_WASI} --no-run {PORTABLE}",
            # The first test that fails ends its program, and would take what it has said with it.
            f"cargo test {FOR_WASI} --no-fail-fast {PORTABLE} -- --nocapture",
        ],
        needs=("wasm32-wasip1", "node"),
    ),
    Step(
        "library",
        "the declarations of the library against upstream's",
        ["cargo test -p slag-library -- --ignored --nocapture"],
        needs=("SLAG_UPSTREAM_LIBRARY", "SLAG_UPSTREAM_MODULES"),
    ),
    Step(
        "modules",
        "upstream's standard modules, read from their sources",
        ["cargo test -p slag --test session -- --ignored"],
        needs=("SLAG_UPSTREAM_MODULES",),
    ),
    Step(
        "bare",
        "a build for a machine without a standard library",
        ["cargo build --release --target thumbv7em-none-eabi -p slag"],
        needs=("thumbv7em-none-eabi",),
    ),
    Step(
        "windows",
        "a build of everything for Windows",
        ["cargo clippy --workspace --all-targets --target x86_64-pc-windows-msvc -- -D warnings"],
        needs=("x86_64-pc-windows-msvc",),
    ),
    Step(
        "packages",
        "the libraries that applications embed, for all platforms",
        ["{python} tools/package.py --out {target}/package all"],
        uses=(
            *("wasm32-unknown-unknown", "node", "aarch64-apple-ios", "aarch64-apple-ios-sim"),
            *("aarch64-linux-android", "x86_64-linux-android", "ANDROID_NDK_HOME", "ANDROID_RUNTIME"),
        ),
    ),
    Step(
        "places",
        "where the fields of structs lie in buffers, by the compilers of the platforms and by upstream",
        ["cargo build --release -p slag-cli", "{python} tools/places.py --slagc {target}/release/slagc"],
        uses=("SLAG_SPIRV_VAL", "SLAG_CHECK_GLSL", "SLAG_CHECK_WGSL", "SLAG_DXC", "METAL_RUN", "SLANG_BIN"),
    ),
    Step(
        "values",
        "what a value starts with that a program does not write, against upstream",
        ["cargo build --release -p slag-cli", "{python} tools/values.py --slagc {target}/release/slagc"],
        needs=("SLANG_BIN",),
        uses=("SLAG_DXC",),
    ),
    Step(
        "inference",
        "which types generic parameters become, and which function a call means, against upstream",
        ["cargo build --release -p slag-cli", "{python} tools/inference.py --slagc {target}/release/slagc"],
        needs=("SLANG_BIN",),
    ),
    Step(
        "gradients",
        "the derivatives of functions, against those that mathematics gives",
        ["cargo build --release -p slag-cli", "{python} tools/gradients.py --slagc {target}/release/slagc"],
        uses=("SLANG_BIN",),
    ),
    Step(
        "mistakes",
        "whether the tool that compares values with upstream's would tell a mistake of slag",
        ["{python} tools/mistakes.py"],
        needs=("SLANG_BIN",),
        uses=("VULKAN_RUN", "VULKAN_DRIVER"),
    ),
    Step(
        "tables",
        "rules that are tables, such as which types convert and which constructor makes a struct, against what upstream has answered",
        [
            "cargo build --release -p slag-cli",
            "{python} tools/tables.py --slagc {target}/release/slagc",
        ],
        # The names of the functions are in it.
        needs=("SLAG_UPSTREAM_LIBRARY",),
    ),
    Step(
        "cost",
        "the time and the memory that a compilation takes, against upstream's library",
        ["{python} tools/cost.py --out {target}/cost"],
        needs=("SLANG_SOURCE", "SLANG_BIN"),
    ),
    Step(
        "conformance",
        "upstream's tests against the ledger, but not on a GPU",
        [
            # Together with `slag-lsp`, `slagc` would get what only an editor needs.
            "cargo build --release -p slag-lsp -p slag-conformance",
            "cargo build --release -p slag-cli",
            judge("check"),
        ],
        needs=("SLANG_SOURCE", "SLANG_SPEC"),
        uses=("SPIRV_DEBUG", "SLAG_SPIRV_VAL", "TINT", "FXC"),
    ),
    Step(
        "gpu",
        "upstream's compute tests against the ledger, on a GPU or on what stands in for it",
        [
            "cargo build --release -p slag-cli -p slag-conformance",
            # The tests that upstream runs on the CPU are shaders too, and more than half of all. The processors wait for the GPU most of the time.
            judge("check --kind compute-cpu", 2 * os.cpu_count()),
            judge("check --kind compute-gpu", 2 * os.cpu_count()),
        ],
        needs=("SLANG_SOURCE", "SLANG_SPEC"),
        uses=("METAL_RUN", "VULKAN_RUN", *DRIVERS, "DIRECT3D_RUN"),
    ),
    Step(
        "rules",
        "the expectations that were written anew, against upstream too",
        ["cargo build --release -p slag-cli -p slag-conformance", judge("rules")],
        needs=("SLANG_SOURCE", "SLANG_SPEC", "SLANG_BIN"),
    ),
    Step(
        "mono",
        "the back half of the compiler alone, on the programs of upstream's tests as text",
        ["cargo build --release -p slag-cli", "{python} tools/mono.py --slagc {target}/release/slagc"],
        needs=("SLANG_SOURCE",),
    ),
    Step(
        "passes",
        "what the passes leave for each target, run without a GPU, against the expected values of the programs",
        [
            "cargo build --release -p slag-cli -p slag-conformance",
            "cargo build --release -p slag-passes --example target-run",
            judge("passes") + " --target-run {target}/release/examples/target-run",
        ],
        needs=("SLANG_SOURCE", "SLANG_SPEC"),
    ),
    Step(
        "validate",
        "the code for all targets, by the validators",
        ["cargo build --release -p slag-cli", "{python} tools/validate.py --slagc {target}/release/slagc"],
        uses=(*VALIDATORS, "TINT", "FXC"),
    ),
    Step(
        "stages",
        "what works in one stage only, in all stages for all targets, by the validators",
        ["cargo build --release -p slag-cli", "{python} tools/stages.py --slagc {target}/release/slagc"],
        uses=(*VALIDATORS, "TINT"),
    ),
]


def run(words, log, environment):
    """Runs a command and appends what it says to a file. Gives whether it went well."""
    log.write(f"$ {' '.join(words)}\n")
    log.flush()
    done = subprocess.run(words, cwd=ROOT, env=environment, stdout=log, stderr=subprocess.STDOUT)
    return done.returncode == 0


def ways(out):
    """What gets the parts: a name, the parts, and a command that is quick when they are there already."""

    def python(tool, *words):
        return [sys.executable, str(TOOLS / "upstream" / tool), *map(str, words)]

    def build(tool, folder):
        return python(tool, "--source", out / "slang", "--out", out / folder, "--jobs", os.cpu_count())

    validators = ["SLAG_SPIRV_VAL", "SLAG_CHECK_GLSL", *(["SLAG_DXC"] if HAS_DXC else [])]
    built = ["SLAG_UPSTREAM_LIBRARY", "SPIRV_DEBUG", "VULKAN_RUN", "DIRECT3D_RUN", *validators]
    # What is built comes from the clone.
    clone = ["SLANG_SOURCE", "SLANG_SPEC", "SLANG_BIN", "SLAG_UPSTREAM_MODULES", *built]
    yield "upstream", clone, python("fetch.py", out)
    yield "validators", validators, build("validators.py", "validators")
    if not IS_WINDOWS:
        yield "library", ["SLAG_UPSTREAM_LIBRARY"], build("library.py", "library")
        yield "debugger", ["SPIRV_DEBUG"], build("debugger.py", "debugger")
        yield "drivers", DRIVERS, python("drivers.py", out / "drivers")
    yield "tint", ["TINT"], python("tint.py", out / "tint")
    if IS_MAC:
        yield "vkd3d", ["DIRECT3D_RUN"], build("vkd3d.py", "vkd3d")
    if platform.system() == "Linux":
        yield "android", ["ANDROID_RUNTIME"], python("android.py", out / "android")
    naga = out / f"naga-{NAGA}"
    if not (naga / f"bin/naga{EXE}").exists():
        words = ["cargo", "install", "naga-cli", "--version", NAGA, "--locked", "--root", str(naga)]
        yield "naga", ["SLAG_CHECK_WGSL"], words
    vulkan = ["cc", "-O2", "-I", str(out / "slang/external/vulkan/include"), *([] if IS_MAC else ["-ldl"])]
    own = [("VULKAN_RUN", "vulkan-run.c", vulkan)]
    if IS_WINDOWS:
        own = [("DIRECT3D_RUN", "d3d12-run.c", [CL, "/nologo", "/O2", "d3d12.lib", "dxgi.lib", "dxguid.lib"])] if CL else []
    if IS_MAC:
        metal = "clang -O2 -fobjc-arc -framework Foundation -framework Metal".split()
        own += [("SLAG_CHECK_METAL", "metal-check.m", metal), ("METAL_RUN", "metal-run.m", metal)]
    for part, file, words in own:
        source, program = TOOLS / file, out / f"{PARTS[part].place}{EXE}"
        if not program.exists() or program.stat().st_mtime < source.stat().st_mtime:
            program.parent.mkdir(parents=True, exist_ok=True)
            result = [f"/Fe:{program}", f"/Fo:{program.parent}{os.sep}"] if IS_WINDOWS else ["-o", str(program)]
            yield source.stem, [part], [words[0], str(source), *words[1:], *result]


def find(name, out):
    """Where a part is, or nothing."""
    part = PARTS[name]
    if name in os.environ:
        return os.environ[name]
    for place in [part.place, part.place + EXE] if part.place else []:
        if (out / place).exists():
            return str(out / place)
    if part.program:
        return shutil.which(part.program)
    system = subprocess.run(["rustc", "--print", "sysroot"], capture_output=True, text=True).stdout.strip()
    return name if system and (pathlib.Path(system) / "lib/rustlib" / name / "lib").exists() else None


def environment(found):
    """The variables of these parts and of no others. Their programs are on the path too, because the tools look there."""
    # What a step checks would depend on the other steps, and some tests start every program that they are told about.
    env = {name: value for name, value in os.environ.items() if name not in PARTS or name in found}
    folders = []
    for name, value in found.items():
        part = PARTS[name]
        if name in os.environ:
            # Options may follow the program.
            value = value.split()[0]
        elif part.options:
            # The words are split at spaces, which the way to the program may have.
            env[name] = f"{part.program} {part.options}"
        elif part.place:
            env[name] = value
        if part.program:
            folders.append(str(pathlib.Path(value).parent))
    # Another driver would give other results than those in the ledger.
    if "DIRECT3D_RUN" in env and (IS_WINDOWS or "MOLTENVK" in env):
        env["DIRECT3D_ADAPTER"] = "warp" if IS_WINDOWS else env["MOLTENVK"]
    else:
        env.pop("DIRECT3D_RUN", None)
    drivers = [env.pop(name) for name in DRIVERS if name in env]
    if drivers:
        env[DRIVERS[0]] = os.pathsep.join(drivers)
    else:
        # Without a driver, the judge would ask for the one of the system and stop when there is none.
        env.pop("VULKAN_RUN", None)
    env["PATH"] = os.pathsep.join([*dict.fromkeys(folders), env["PATH"]])
    return env


def check_rust():
    wanted = re.search(r'^rust-version = "(.*)"', (ROOT / "Cargo.toml").read_text(), re.M)[1]
    if not shutil.which("cargo"):
        sys.exit(f"cargo is not on the path. Rust {wanted} or newer is needed")
    have = subprocess.run(["cargo", "--version"], capture_output=True, text=True, check=True).stdout.split()[1]
    if [int(n) for n in have.split(".")[:2]] < [int(n) for n in wanted.split(".")[:2]]:
        sys.exit(f"cargo is version {have}, but Rust {wanted} or newer is needed")


# With this, a step starts a line that a person should see even when all went well.
ATTENTION = "attention: "
# Programs that go on after a mistake say what it was long before their last lines.
MISTAKE = re.compile(r"^error|panicked at|FAILED|^Traceback|: error:")


def told(lines):
    """The part of an output that shows what went wrong."""
    first = next((i for i, line in enumerate(lines) if MISTAKE.search(line)), len(lines))
    return lines[-30:] if first >= len(lines) - 30 else [*lines[first : first + 20], "...", *lines[-10:]]


def attempt(name, log, commands, env):
    """Runs commands one after the other until one fails, and tells how it went. Gives whether all went well."""
    print(f"{name:15} ", end="", flush=True)
    times = []

    def is_run(words):
        start = time.monotonic()
        is_good = run(words, file, env)
        times.append(round(time.monotonic() - start))
        return is_good

    with log.open("w") as file:
        is_good = all(map(is_run, commands))
    # Mostly it is the build that takes the time, and nobody would look there.
    parts = f" ({' + '.join(map(str, times))})" if len(times) > 1 else ""
    print(f"{'ok' if is_good else 'FAILED':6} {sum(times):5} s{parts}", flush=True)
    lines = log.read_text(errors="replace").splitlines()
    print("".join(f"    {line}\n" for line in lines if line.startswith(ATTENTION)), end="", flush=True)
    if not is_good:
        print("".join(f"    {line}\n" for line in told(lines)), f"    all of it: {log}", sep="", flush=True)
    return is_good


def main():
    about = __doc__.format(steps="\n".join(f"    {s.name:12} {s.what}" for s in STEPS))
    parser = argparse.ArgumentParser(description=about, formatter_class=argparse.RawDescriptionHelpFormatter)
    fetch = parser.add_mutually_exclusive_group()
    fetch.add_argument("--no-fetch", action="store_true", help="take only the parts that are there")
    fetch.add_argument("--fetch-only", action="store_true", help="get the parts that the steps need, and stop")
    parser.add_argument("--without", default="", metavar="part,...", help="leave these parts out")
    parser.add_argument("steps", nargs="*", metavar="step", help="only these")
    options = parser.parse_args()
    unknown = [name for name in options.steps if name not in [s.name for s in STEPS]]
    if unknown:
        parser.error(f"there is no step '{unknown[0]}'")
    left_out = [name for name in options.without.split(",") if name]
    unknown = [name for name in left_out if name not in PARTS]
    if unknown:
        parser.error(f"there is no part '{unknown[0]}'")
    check_rust()
    words = ["cargo", "metadata", "--no-deps", "--format-version", "1"]
    target = pathlib.Path(json.loads(subprocess.check_output(words, cwd=ROOT))["target_directory"])
    out, logs = target / "upstream", target / "check"
    logs.mkdir(parents=True, exist_ok=True)

    steps = [s for s in STEPS if not options.steps or s.name in options.steps]
    parts = dict.fromkeys(name for s in steps for name in (*s.needs, *s.uses))
    wanted = [name for name in parts if name not in left_out]
    failed = []
    # Cargo would put what other programs are made of beside our own.
    outside = {name: value for name, value in os.environ.items() if name != "CARGO_TARGET_DIR"}
    for name, got, words in [] if options.no_fetch else ways(out):
        is_wanted = any(part in wanted and part not in os.environ for part in got)
        if is_wanted and not attempt(f"get {name}", logs / f"get-{name}.txt", [words], outside):
            failed.append(f"get {name}")
    if options.fetch_only:
        sys.exit(f"\nfailed: {', '.join(failed)}" if failed else 0)
    found = {name: place for name in wanted if (place := find(name, out))}
    for step in steps:
        if any(name not in found for name in step.needs):
            print(f"{step.name:15} cannot run here", flush=True)
            continue
        commands = [[w.format(target=target, python=sys.executable) for w in c.split()] for c in step.commands]
        env = environment({name: found[name] for name in (*step.needs, *step.uses) if name in found})
        if not attempt(step.name, logs / f"{step.name}.txt", commands, env):
            failed.append(step.name)

    lacks = [name for name in parts if name not in found]
    if lacks:
        print("\nNobody has checked")
        for name in lacks:
            print(f"- {PARTS[name].lost} ({name})")
    if failed:
        sys.exit(f"\nfailed: {', '.join(failed)}")


if __name__ == "__main__":
    main()
