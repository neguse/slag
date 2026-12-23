#!/usr/bin/env python3
"""Builds the library in the form that hosts embed.

    python3 tools/package.py --out DIR [TARGET ...]

A target is a Rust one, such as aarch64-apple-ios. Without any, it is the one of this machine.
Each platform gets a static library to use with slag.h. wasm32-unknown-unknown gets a module with its JavaScript.

The code of slag comes with parts of the Rust standard library, whose names clash with those of another Rust library in the same application.
So each static library holds a single object file in which only the functions of slag.h can be seen.
Only what these functions need is taken into it, because a linker cannot take apart an object file as well as a library.
"""

import argparse
import gzip
import os
import pathlib
import re
import shutil
import struct
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
HEADER = ROOT / "crates/slag-capi/include/slag.h"
EXAMPLES = ROOT / "crates/slag-capi/examples"
SCRIPTS = ROOT / "crates/slag-wasm/js"
WASM = "wasm32-unknown-unknown"

# The oldest system that the library runs on, by the end of the Rust target: SDK, name for the linker, version, option of clang.
APPLE = {
    "apple-darwin": ("macosx", "macos", "11.0", "-mmacosx-version-min=11.0"),
    "apple-ios": ("iphoneos", "ios", "13.0", "-miphoneos-version-min=13.0"),
    "apple-ios-sim": ("iphonesimulator", "ios-simulator", "14.0", "-mios-simulator-version-min=14.0"),
}


def run(*command, **options):
    return subprocess.run([str(c) for c in command], check=True, text=True, stdout=subprocess.PIPE, **options).stdout


def functions():
    """The names that hosts use."""
    names = re.findall(r"^[a-z].*?\b(slag_\w+)\(.*\);$", HEADER.read_text(), re.M)
    assert "slag_compile" in names
    return names


def rust_tool(name, *arguments):
    """Runs a tool that comes with the compiler."""
    host = re.search(r"host: (\S+)", run("rustc", "-vV"))[1]
    root = pathlib.Path(run("rustc", "--print", "sysroot").strip())
    # The tools do not find the library of LLVM on their own.
    paths = {"DYLD_FALLBACK_LIBRARY_PATH": str(root / "lib"), "LD_LIBRARY_PATH": str(root / "lib")}
    run(root / "lib/rustlib" / host / "bin" / name, *arguments, env=dict(os.environ, **paths))


def build(target):
    """The library as Rust makes it."""
    package, kind, name = ("slag-wasm", "cdylib", "slag_wasm.wasm") if target == WASM else ("slag-capi", "staticlib", "libslag_capi.a")
    command = ["cargo", "rustc", "-p", package, "--lib", "--profile", "embed", "--crate-type", kind, "--target", target]
    environment = dict(os.environ)
    for end, (_, _, version, _) in APPLE.items():
        if target.endswith(end):
            system = {"apple-darwin": "MACOSX"}.get(end, "IPHONEOS")
            environment[f"{system}_DEPLOYMENT_TARGET"] = version
    run(*command, cwd=ROOT, env=environment)
    metadata = run("cargo", "metadata", "--format-version", "1", "--no-deps", cwd=ROOT)
    folder = re.search(r'"target_directory":"([^"]+)"', metadata)[1]
    return pathlib.Path(folder) / target / "embed" / name


def apple(target, library, out, folder):
    sdk, platform, version, _ = next(v for end, v in APPLE.items() if target.endswith(end))
    tool = lambda name: run("xcrun", "--sdk", sdk, "--find", name).strip()
    names = ["_" + n for n in functions()]
    kept, whole = folder / "names", folder / "slag.o"
    kept.write_text("\n".join(names) + "\n")
    arch = {"aarch64": "arm64"}.get(target.split("-")[0], target.split("-")[0])
    sdk_version = run("xcrun", "--sdk", sdk, "--show-sdk-version").strip()
    needed = [a for n in names for a in ("-u", n)]
    run(tool("ld"), "-r", "-arch", arch, "-platform_version", platform, version, sdk_version,
        "-exported_symbols_list", kept, *needed, library, "-o", whole)
    run(tool("libtool"), "-static", "-D", "-o", out, whole)


def archive(path, content, names):
    """Writes a static library with one object file. The archivers of some systems cannot read the files of others."""
    def member(name, data):
        head = f"{name:<16}{0:<12}{0:<6}{0:<6}{644:<8}{len(data):<10}`\n".encode()
        return head + data + b"\n" * (len(data) % 2)
    table = "".join(n + "\0" for n in names).encode()
    index = lambda at: struct.pack(">I", len(names)) + struct.pack(">I", at) * len(names) + table
    start = b"!<arch>\n"
    at = len(start) + len(member("/", index(0)))
    path.write_bytes(start + member("/", index(at)) + member("slag.o/", content))


def elf(library, out, folder):
    names = functions()
    kept, whole = folder / "names", folder / "slag.o"
    kept.write_text("\n".join(names) + "\n")
    needed = [a for n in names for a in ("-u", n)]
    rust_tool("rust-lld", "-flavor", "gnu", "-r", *needed, library, "-o", whole)
    rust_tool("rust-objcopy", f"--keep-global-symbols={kept}", "--strip-debug", whole)
    archive(out, whole.read_bytes(), names)


def nm():
    return ["xcrun", "nm"] if sys.platform == "darwin" else ["nm"]


def check_names(library):
    """Nothing else may be visible, or it can clash with the application."""
    lines = run(*nm(), "-g", library).splitlines()
    symbols = [l.split() for l in lines if re.match(r"^[0-9a-f ]+ [A-Za-z] ", l)]
    seen = {s[2].lstrip("_") for s in symbols if len(s) == 3}
    if seen != set(functions()):
        sys.exit(f"{library} shows other names than slag.h: {sorted(seen ^ set(functions()))[:20]}")
    return sorted(s[-1].lstrip("_") for s in symbols if s[0] == "U")


def compiler(target):
    """A C compiler for the target, if this machine has one."""
    for end, (sdk, _, _, minimum) in APPLE.items():
        if target.endswith(end) and sys.platform == "darwin":
            arch = "arm64" if target.startswith("aarch64") else "x86_64"
            root = run("xcrun", "--sdk", sdk, "--show-sdk-path").strip()
            return ["xcrun", "clang", "-arch", arch, "-isysroot", root, minimum, "-Wl,-dead_strip"]
    if "-linux-" in target and sys.platform == "linux" and "android" not in target:
        return ["cc", "-Wl,--gc-sections", "-lpthread", "-ldl", "-lm"]
    return None


def try_out(target, library, folder, is_host):
    """Links the examples and gives the size that the library adds to an application."""
    cc = compiler(target)
    if not cc:
        return None
    empty = folder / "empty.c"
    empty.write_text("int main(void) { return 0; }\n")
    def link(source, *more):
        to = folder / source.stem
        run(cc[0], *cc[1:], "-std=c99", "-O1", "-s", "-I", HEADER.parent, source, *more, "-o", to, stderr=subprocess.DEVNULL)
        return to
    added = link(EXAMPLES / "compile.c", library).stat().st_size - link(empty).stat().st_size
    if is_host:
        printed = run(link(EXAMPLES / "run.c", library))
        if printed != "0: 10.500000\n1: 20.500000\n2: 30.500000\n3: 40.500000\n10.5\n20.5\n30.5\n40.5\n":
            sys.exit(f"examples/run.c printed something else:\n{printed}")
    return added


def wasm(made, out):
    """Puts the module next to its JavaScript, and tries both out."""
    for name in ("slag.js", "slag.d.ts", "interface.d.ts", "package.json"):
        shutil.copy(SCRIPTS / name, out)
    module = out / "slag.wasm"
    shutil.copy(made, module)
    size = f"{module.stat().st_size / 1e6:.1f} MB, {len(gzip.compress(module.read_bytes())) / 1e6:.2f} MB with gzip"
    if not shutil.which("node"):
        return size + ", not tried out, because there is no node here"
    tests = subprocess.run(["node", "--test-reporter=spec", SCRIPTS / "test.mjs", module], text=True, stdout=subprocess.PIPE)
    if tests.returncode:
        sys.exit(tests.stdout)
    return size


def library(target, made, out, host):
    """Makes the static library, looks at its names and links something with it."""
    whole = out / "libslag.a"
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder)
        if "-apple-" in target:
            apple(target, made, whole, folder)
        elif "-linux-" in target:
            elf(made, whole, folder)
        else:
            sys.exit(f"this script does not know how to put together a library for {target}")
        needs = check_names(whole)
        added = try_out(target, whole, folder, target == host)
    size = f"{whole.stat().st_size / 1e6:.1f} MB, needs {len(needs)} functions of the system"
    return size + (f", adds {added / 1e6:.1f} MB to an application" if added else ", not linked, because there is no C compiler for it here")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--out", type=pathlib.Path, required=True)
    parser.add_argument("targets", nargs="*")
    arguments = parser.parse_args()
    host = re.search(r"host: (\S+)", run("rustc", "-vV"))[1]
    (arguments.out / "include").mkdir(parents=True, exist_ok=True)
    shutil.copy(HEADER, arguments.out / "include")
    for target in arguments.targets or [host]:
        out = arguments.out / target
        out.mkdir(exist_ok=True)
        made = build(target)
        print(f"{out}: {wasm(made, out) if target == WASM else library(target, made, out, host)}")


main()
