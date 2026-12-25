#!/usr/bin/env python3
"""Makes the text of upstream's core library, which the tests of `slag-library` compare with that of slag.

Upstream's sources hold the library only as C++ code that prints it.
The compilers that upstream releases can print it too, but they are older or newer than the pinned revision.
So this builds the small part of upstream that prints the library, which takes a minute, and runs it.

    python3 tools/upstream/library.py --source target/upstream/slang --out target/upstream/library

The source is a clone that `tools/upstream/fetch.py` makes.
CMake, Ninja and a C++ compiler are needed.
"""

import argparse
import pathlib

import shared

TEXTS = ["core.slang", "hlsl.slang", "diff.slang", "glsl.slang"]

# Everything else of upstream is large, and its build does not ask for it with the options below.
FOLDERS = [
    "CMakeLists.txt",
    "cmake",
    "docs/user-guide",
    "examples",
    "external",
    "extras/pkgconfig",
    "generated",
    "include",
    "prelude",
    "slang-tag-version.h.in",
    "source",
    "tools",
]
SUBMODULES = ["cmark", "fast_float", "lua", "lz4", "mimalloc", "miniz", "spirv-headers", "unordered_dense", "vulkan"]
OFF = ["DXIL", "EXAMPLES", "GFX", "REPLAYER", "SLANG_GLSLANG", "SLANG_RHI", "TESTS"]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--source", type=pathlib.Path, required=True, help="clone of shader-slang/slang")
    parser.add_argument("--out", type=pathlib.Path, required=True, help="folder for the texts")
    parser.add_argument("--jobs", type=int, default=4)
    options = parser.parse_args()
    build = shared.Build(options.source, options.out, "library")
    if build.is_done():
        return
    build.copy(FOLDERS, SUBMODULES)
    build.make(
        build.tree,
        "library-text",
        options.jobs,
        *[f"-DSLANG_ENABLE_{name}=OFF" for name in OFF],
        "-DSLANG_SLANG_LLVM_FLAVOR=DISABLE",
        f"-DCMAKE_PROJECT_slang_INCLUDE={shared.HERE / 'library' / 'text.cmake'}",
    )
    shared.run(build.build / "library-text", build.out)
    build.finish()
    for name in TEXTS:
        print(f"{(build.out / name).stat().st_size:>9}  {build.out / name}")


if __name__ == "__main__":
    main()
