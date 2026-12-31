#!/usr/bin/env python3
"""Builds the library in the form that hosts embed.

    python3 tools/package.py --out DIR [TARGET ...]

A target is a Rust one, such as aarch64-apple-ios.
Without any, it is the one of this machine, and `all` stands for all that the Rust here can build for, or for those in the variable SLAG_PACKAGES.
Each platform gets a static library to use with slag.h, and macOS, Linux and Android also a shared one.
Windows gets only a shared one, `slag.dll`, with the `slag.lib` that linkers want.
Those for the systems of Apple also come together as `slag.xcframework`, which Xcode takes as it is.
The folder `licenses` has what an application with slag in it has to show.
wasm32-unknown-unknown gets a module with its JavaScript.
A shared library for Android needs the NDK, whose folder the variable ANDROID_NDK_HOME names.
Linux tries it out if ANDROID_RUNTIME names the folder that `tools/upstream/android.py` fills, and macOS tries out those for the simulator of iOS.
That for Windows needs Windows with the compilers of Visual Studio.

The code of slag comes with parts of the Rust standard library, whose names clash with those of another Rust library in the same application.
So each static library holds a single object file in which only the functions of slag.h can be seen.
Only what these functions need is taken into it, because a linker cannot take apart an object file as well as a library.
Nothing makes such an object file for Windows, but a DLL shows no other names either.
"""

import argparse
import concurrent.futures
import contextlib
import gzip
import json
import os
import pathlib
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import typing

import device

ROOT = pathlib.Path(__file__).resolve().parent.parent
HEADER = ROOT / "crates/slag-capi/include/slag.h"
EXAMPLES = ROOT / "crates/slag-capi/examples"
SCRIPTS = ROOT / "crates/slag-wasm/js"
NO_FILES = ROOT / "tools/no_files.rs"
NOTICES = (ROOT / "LICENSE", ROOT / "THIRD-PARTY-NOTICES.txt")
WASM = "wasm32-unknown-unknown"


class Apple(typing.NamedTuple):
    sdk: str
    # The name for the linker.
    platform: str
    # The oldest system that the library runs on, and what clang and Swift call this version of the system.
    version: str
    triple: str


# By the end of the Rust target.
APPLE = {
    "apple-darwin": Apple("macosx", "macos", "11.0", "macosx{}"),
    "apple-ios": Apple("iphoneos", "ios", "13.0", "ios{}"),
    "apple-ios-sim": Apple("iphonesimulator", "ios-simulator", "14.0", "ios{}-simulator"),
}
# The oldest Android for the shared library, by the number of its interface.
ANDROID = 24
# Newer devices with Android have pages of this size, and do not load a library whose parts can only stand at smaller steps.
PAGE = 16384
# What the library may add to an application, in millions of bytes. docs/architecture.md has the reasons.
MOST_ADDED = 12
MOST_WASM = 4

# What the library may need of the system: memory, locks, what the processor can do, the way back from a panic, and the standard error for the last words of a process.
# slag promises not to touch files, the environment, threads, processes and the clock, so somebody has to look at every other function.
NEEDED = set(
    """
    abort bcmp bzero calloc fmod free malloc memcmp memcpy memmove memset memset_pattern16 posix_memalign realloc strlen
    __errno __errno_location __error __xpg_strerror_r strerror_r write writev
    _Unwind_Backtrace _Unwind_DeleteException _Unwind_GetDataRelBase _Unwind_GetIP _Unwind_GetIPInfo
    _Unwind_GetLanguageSpecificData _Unwind_GetRegionStart _Unwind_GetTextRelBase _Unwind_RaiseException _Unwind_Resume
    _Unwind_SetGR _Unwind_SetIP dl_iterate_phdr
    _dyld_get_image_header _dyld_get_image_name _dyld_get_image_vmaddr_slide _dyld_image_count
    __cxa_thread_atexit_impl __dso_handle __tls_get_addr _tlv_atexit _tlv_bootstrap dyld_stub_binder
    pthread_getspecific pthread_key_create pthread_key_delete pthread_setspecific
    pthread_mutex_destroy pthread_mutex_init pthread_mutex_lock pthread_mutex_unlock
    pthread_mutexattr_destroy pthread_mutexattr_init pthread_mutexattr_settype
    dispatch_release dispatch_semaphore_create dispatch_semaphore_signal dispatch_semaphore_wait
    getauxval gettid pthread_threadid_np syscall
    """.split()
)


# What `examples/run.c` prints.
PRINTED = "0: 10.500000\n1: 20.500000\n2: 30.500000\n3: 40.500000\n10.5\n20.5\n30.5\n40.5\n"
# The libraries that every Windows has.
WINDOWS = re.compile(r"(kernel32|ntdll|advapi32|bcryptprimitives|ucrtbase|api-ms-win-.*)\.dll")


def run(*command, **options):
    return subprocess.run([str(c) for c in command], check=True, text=True, stdout=subprocess.PIPE, **options).stdout


def functions():
    """The names that hosts use."""
    names = re.findall(r"^[a-z].*?\b(slag_\w+)\(.*\);$", HEADER.read_text(), re.M)
    assert "slag_compile" in names
    return names


def this_machine():
    return re.search(r"host: (\S+)", run("rustc", "-vV"))[1]


def folder_of_rust():
    return pathlib.Path(run("rustc", "--print", "sysroot").strip()) / "lib"


def notices(out):
    """Puts together what has to go along with the library, because it contains parts of works by others."""
    of_rust = folder_of_rust().parent / "share/doc/rust/COPYRIGHT-library.html"
    if not of_rust.exists():
        sys.exit(f"the package needs the notices of the Rust Standard Library, but there is no {of_rust}")
    out.mkdir(exist_ok=True)
    for file in (*NOTICES, of_rust):
        shutil.copy(file, out)


def rust_tool(name, *arguments):
    """Runs a tool that comes with the compiler."""
    libraries = folder_of_rust()
    # The tools do not find the library of LLVM on their own.
    paths = {"DYLD_FALLBACK_LIBRARY_PATH": str(libraries), "LD_LIBRARY_PATH": str(libraries)}
    run(libraries / "rustlib" / this_machine() / "bin" / name, *arguments, env=dict(os.environ, **paths))


def apple(target):
    return next((a for end, a in APPLE.items() if target.endswith(end)), None)


def arch(target):
    """What Apple calls the processor."""
    return target.split("-")[0].replace("aarch64", "arm64")


def triple(target):
    """What the compilers of Apple call the target together with its oldest system."""
    a = apple(target)
    return f"{arch(target)}-apple-{a.triple.format(a.version)}"


def is_windows(target):
    return target.endswith("-windows-msvc")


def all_targets():
    """Those that the variable names, or else all that both this script and the Rust here know."""
    if named := os.environ.get("SLAG_PACKAGES"):
        return named.split()
    here = sorted(f.parent.name for f in (folder_of_rust() / "rustlib").glob("*/lib"))

    def can_build(t):
        # The tools for libraries of other systems are missing on Windows, and only Windows has those for its own.
        if sys.platform == "win32":
            return t in (WASM, this_machine())
        return t == WASM or "-linux-" in t or apple(t) and sys.platform == "darwin"

    return [t for t in here if can_build(t)]


def build(target):
    """The library as Rust makes it."""
    package, kind, name, more = "slag-capi", "staticlib", "libslag_capi.a", []
    if target == WASM:
        package, kind, name = "slag-wasm", "cdylib", "slag_wasm.wasm"
    elif is_windows(target):
        kind, name = "cdylib", "slag_capi.dll"
        # Without the first, it would need a DLL that comes with a compiler. Without the second, the time would be in it.
        more = ["--", "-C", "target-feature=+crt-static", "-C", "link-arg=/Brepro"]
    environment = dict(os.environ)
    # Rust takes a later version for processors that came later.
    for system, end in (("MACOSX", "apple-darwin"), ("IPHONEOS", "apple-ios")):
        environment[f"{system}_DEPLOYMENT_TARGET"] = APPLE[end].version
    metadata = json.loads(run("cargo", "metadata", "--format-version", "1", "--no-deps", cwd=ROOT))
    # Only one build at a time can write to a folder, and the last part of a build takes one processor for half a minute.
    folder = pathlib.Path(metadata["target_directory"]) / "package-build" / target
    words = ["-p", package, "--lib", "--profile", "embed", "--crate-type", kind, "--target", target, "--target-dir", folder]
    run("cargo", "rustc", *words, *more, cwd=ROOT, env=environment)
    return folder / target / "embed" / name


def one_object(target, library, folder):
    """Puts everything that the functions of slag.h need into one object file, in which only they can be seen."""
    names, kept, no_files, whole = functions(), folder / "names", folder / "no_files.o", folder / "slag.o"
    kept.write_text("".join(f"_{n}\n" if apple(target) else f"{n}\n" for n in names))
    words = ["--edition", "2024", "--crate-type", "lib", "--emit", "obj", "-O", "-C", "panic=abort", "--target", target]
    run("rustc", *words, NO_FILES, "-o", no_files)
    needed = [w for n in kept.read_text().split() for w in ("-u", n)]
    if a := apple(target):
        version = run("xcrun", "--sdk", a.sdk, "--show-sdk-version").strip()
        run("xcrun", "--sdk", a.sdk, "ld", "-r", "-arch", arch(target), "-platform_version", a.platform, a.version, version,
            "-exported_symbols_list", kept, *needed, library, no_files, "-o", whole)
    else:
        rust_tool("rust-lld", "-flavor", "gnu", "-r", *needed, library, no_files, "-o", whole)
        rust_tool("rust-objcopy", f"--keep-global-symbols={kept}", "--strip-debug", whole)
    return whole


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


def names_in(target, library, *options):
    """What others can see in a library, and what it needs of others."""
    nm = ["xcrun", "nm"] if sys.platform == "darwin" else ["nm"]
    seen, needed = set(), set()
    for kind, name in re.findall(r"^[0-9a-f ]+ ([A-Za-z]) (\S+)$", run(*nm, *options, library), re.M):
        # In the files of Apple, the names of C have one more character.
        name = name[1:] if apple(target) and name[0] == "_" else name
        (needed if kind in "Uwv" else seen).add(name)
    return seen, needed


def check_names(library, seen):
    """What else others could see would clash with their own names."""
    if seen != set(functions()):
        sys.exit(f"{library} shows other names than slag.h: {sorted(seen ^ set(functions()))[:20]}")


def check_pages(library):
    """Reads the table of the parts that a system loads. Only machines with 64 bits have larger pages."""
    data = library.read_bytes()
    if data[4] != 2:
        return
    table = struct.unpack_from("<Q", data, 32)[0]
    length, count = struct.unpack_from("<HH", data, 54)
    for at in range(table, table + length * count, length):
        kind, _, offset, address, _, _, _, step = struct.unpack_from("<IIQQQQQQ", data, at)
        if kind == 1 and (step % PAGE or (address - offset) % PAGE):
            sys.exit(f"{library} has a part that a device with pages of {PAGE} bytes cannot load")


def linker(target):
    """Something that makes a program or a library for the target with a C compiler, if this machine has one."""
    after = ["-lm", "-ldl"]
    if a := apple(target):
        sdk = run("xcrun", "--sdk", a.sdk, "--show-sdk-path").strip()
        cc, after = ["xcrun", "clang", "-target", triple(target), "-isysroot", sdk, "-Wl,-dead_strip"], []
    elif "android" in target and "ANDROID_NDK_HOME" in os.environ:
        clang = next(pathlib.Path(os.environ["ANDROID_NDK_HOME"]).glob("toolchains/llvm/prebuilt/*/bin/clang"))
        cc = [clang, f"--target={target}{ANDROID}", "-Wl,--gc-sections,-s"]
    elif target == this_machine():
        cc, after = ["cc", "-Wl,--gc-sections,-s"], [*after, "-lpthread"]
    else:
        return None

    def link(to, *words):
        # Linkers of ELF take from a library only what something before it needs.
        run(*cc, *words, *after, "-o", to)
        return to

    return link


def shared(target, link, static, kept, out):
    """Links the static library into one that applications load."""
    if apple(target):
        words = ["-dynamiclib", "-install_name", "@rpath/libslag.dylib", f"-Wl,-exported_symbols_list,{kept},-x"]
        library = link(out / "libslag.dylib", *words, f"-Wl,-force_load,{static}")
        seen, _ = names_in(target, library, "-g")
    else:
        words = ["-shared", f"-Wl,-soname,libslag.so,-z,max-page-size={PAGE}"]
        library = link(out / "libslag.so", *words, f"-Wl,--whole-archive,{static},--no-whole-archive")
        seen, _ = names_in(target, library, "-D")
        check_pages(library)
    check_names(library, seen)
    return library


@contextlib.contextmanager
def starters(targets):
    """What starts a program, for each target whose programs can run on this machine."""
    processor = this_machine().split("-")[0]
    found = {this_machine(): []}
    if runtime := os.environ.get("ANDROID_RUNTIME"):
        # The C library looks for its settings in the places of a device, and does without them.
        found[f"{processor}-linux-android"] = ["env", f"LD_LIBRARY_PATH={runtime}", f"{runtime}/linker64"]
    phone = f"{processor}-apple-ios-sim"
    with device.simulator() if phone in targets else contextlib.nullcontext() as start:
        if start:
            found[phone] = start
        elif phone in targets:
            print("attention: Xcode has no simulator for iOS, so nobody has run the library for it", flush=True)
        yield found


def try_out(target, link, libraries, folder, start):
    """Links the examples with each library, and gives the size that the static one adds to an application."""
    empty = folder / "empty.c"
    empty.write_text("int main(void) { return 0; }\n")
    words = ["-std=c99", "-O1", "-I", HEADER.parent]

    def size(source, *more):
        program = link(folder / source.stem, *words, source, *more)
        # Applications are given away without the names in them.
        if apple(target):
            run("xcrun", "strip", program)
        return program.stat().st_size

    added = size(EXAMPLES / "compile.c", libraries[0]) - size(empty)
    if added > MOST_ADDED * 1e6:
        sys.exit(f"{libraries[0]} adds {added / 1e6:.1f} MB to an application, and {MOST_ADDED} MB is the most")
    for library in [] if start is None else libraries:
        program = link(folder / "run", *words, EXAMPLES / "run.c", library, f"-Wl,-rpath,{library.parent.resolve()}")
        if (printed := run(*start, program)) != PRINTED:
            sys.exit(f"examples/run.c printed something else with {library}:\n{printed}")
    return added


def library(target, made, out, start):
    """Makes the libraries for one target, looks at their names and links something with them. `start` starts programs for it."""
    static = out / "libslag.a"
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder)
        whole = one_object(target, made, folder)
        if apple(target):
            run("xcrun", "libtool", "-static", "-D", "-o", static, whole)
        else:
            archive(static, whole.read_bytes(), functions())
        seen, needed = names_in(target, static, "-g")
        check_names(static, seen)
        if new := needed - NEEDED:
            sys.exit(f"{static} needs functions of the system that nobody has looked at: {sorted(new)}")
        size = f"{static.stat().st_size / 1e6:.1f} MB"
        link = linker(target)
        if not link:
            return f"{size}, not linked, because there is no C compiler for it here"
        libraries = [static]
        # An application for iOS holds its code itself.
        if "-ios" not in target:
            libraries.append(shared(target, link, static, folder / "names", out))
        added = try_out(target, link, libraries, folder, start)
        return f"{size}, adds {added / 1e6:.1f} MB to an application" + (", not tried out here" if start is None else "")


def names_in_dll(library):
    """What others can use in a DLL, and which ones it needs itself."""
    data = library.read_bytes()

    def number(at, size=4):
        return int.from_bytes(data[at : at + size], "little")

    head = number(0x3C) + 4
    # The table of the parts comes after the header, whose first part says how long the second one is.
    more = head + 20
    parts = range(more + number(head + 16, 2), len(data), 40)[: number(head + 2, 2)]

    def place(address):
        return next(number(p + 20) + address - number(p + 12) for p in parts if 0 <= address - number(p + 12) < number(p + 8))

    def text(at):
        start = place(number(at))
        return data[start : data.index(b"\0", start)].decode()

    given, taken = place(number(more + 112)), place(number(more + 120))
    names = place(number(given + 32))
    seen = {text(names + 4 * i) for i in range(number(given + 24))}
    needed = set()
    while number(taken + 12):
        needed.add(text(taken + 12))
        taken += 20
    return seen, needed


def dll(target, made, out):
    """Gives the library for Windows its name, makes the file that linkers want with it, and tries both out."""
    library, for_linkers = out / "slag.dll", out / "slag.lib"
    shutil.copy(made, library)
    seen, needed = names_in_dll(library)
    check_names(library, seen)
    if new := [n for n in needed if not WINDOWS.fullmatch(n.lower())]:
        sys.exit(f"{library} needs what not every Windows has: {sorted(new)}")
    size = library.stat().st_size
    if size > MOST_ADDED * 1e6:
        sys.exit(f"{library} has {size / 1e6:.1f} MB, and {MOST_ADDED} MB is the most")
    said = f"{size / 1e6:.1f} MB"
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder)
        names = folder / "slag.def"
        names.write_text("LIBRARY slag.dll\nEXPORTS\n" + "".join(f"{n}\n" for n in functions()))
        machine = "x64" if target.startswith("x86_64") else "arm64"
        rust_tool("rust-lld", "-flavor", "link", "/lib", f"/def:{names}", f"/machine:{machine}", f"/out:{for_linkers}")
        # The first one is only there in the command prompt of Visual Studio. The other one finds the headers and the libraries itself.
        cc = shutil.which("cl") or shutil.which("clang-cl")
        if not cc or target != this_machine():
            return f"{said}, not tried out here"
        shutil.copy(library, folder)
        for source in ("compile.c", "run.c"):
            run(cc, "/nologo", "/I", HEADER.parent, EXAMPLES / source, for_linkers, cwd=folder)
        if (printed := run(folder / "run.exe", cwd=folder)) != PRINTED:
            sys.exit(f"examples/run.c printed something else with {library}:\n{printed}")
    return said


def wasm(made, out):
    """Puts the module next to its JavaScript, and tries both out."""
    for name in ("slag.js", "slag.d.ts", "interface.d.ts", "package.json"):
        shutil.copy(SCRIPTS / name, out)
    # This folder is a whole package for JavaScript, which people take without the others.
    notices(out / "licenses")
    module = out / "slag.wasm"
    shutil.copy(made, module)
    packed = len(gzip.compress(module.read_bytes()))
    if packed > MOST_WASM * 1e6:
        sys.exit(f"{module} has {packed / 1e6:.2f} MB with gzip, and {MOST_WASM} MB is the most")
    size = f"{module.stat().st_size / 1e6:.1f} MB, {packed / 1e6:.2f} MB with gzip"
    if not shutil.which("node"):
        return size + ", not tried out, because there is no node here"
    tests = subprocess.run(["node", "--test-reporter=spec", SCRIPTS / "test.mjs", module], text=True, stdout=subprocess.PIPE)
    if tests.returncode:
        sys.exit(tests.stdout)
    return size


def xcframework(targets, out):
    """Puts the static libraries for the systems of Apple together, and uses each one from Swift."""
    to = out / "slag.xcframework"
    shutil.rmtree(to, ignore_errors=True)
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder)
        # Xcode copies the headers of all frameworks to one place, so these need a folder with a name of their own.
        headers = folder / "headers/slag"
        headers.mkdir(parents=True)
        shutil.copy(HEADER, headers)
        (headers / "module.modulemap").write_text('module slag {\n    header "slag.h"\n    export *\n}\n')
        words = []
        for a in APPLE.values():
            # A framework has one file for all processors of a system.
            ours = [t for t in targets if apple(t) == a]
            if not ours:
                continue
            library = folder / a.sdk / "libslag.a"
            library.parent.mkdir()
            run("xcrun", "lipo", "-create", *(out / t / "libslag.a" for t in ours), "-output", library)
            words += ["-library", library, "-headers", headers.parent]
            for t in ours:
                program = folder / f"metal-{t}"
                swift = ["-target", triple(t), "-I", headers.parent, EXAMPLES / "metal.swift", library, "-o", program]
                run("xcrun", "--sdk", a.sdk, "swiftc", *swift)
                if t == this_machine() and (printed := run(program)) != "10.5\n20.5\n30.5\n40.5\n":
                    sys.exit(f"examples/metal.swift printed something else:\n{printed}")
        run("xcodebuild", "-create-xcframework", *words, "-output", to)
    return ", ".join(sorted(f.name for f in to.iterdir() if f.is_dir()))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--out", type=pathlib.Path, required=True)
    parser.add_argument("targets", nargs="*")
    arguments = parser.parse_args()
    targets = all_targets() if arguments.targets == ["all"] else arguments.targets or [this_machine()]
    for t in targets:
        if t != WASM and "-linux-" not in t and not is_windows(t) and not apple(t):
            sys.exit(f"this script does not know how to put together a library for {t}")
    out = arguments.out
    (out / "include").mkdir(parents=True, exist_ok=True)
    shutil.copy(HEADER, out / "include")
    notices(out / "licenses")
    with concurrent.futures.ThreadPoolExecutor() as pool:
        libraries = list(pool.map(build, targets))
    # The simulator needs so much memory that beside the builds, both would be slower on a small machine.
    with starters(targets) as starts:
        for t, made in zip(targets, libraries):
            to = out / t
            to.mkdir(exist_ok=True)
            said = wasm(made, to) if t == WASM else dll(t, made, to) if is_windows(t) else library(t, made, to, starts.get(t))
            print(f"{to}: {said}", flush=True)
    if of_apple := [t for t in targets if apple(t)]:
        print(f"{out / 'slag.xcframework'}: {xcframework(of_apple, out)}")


main()
