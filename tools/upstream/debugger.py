#!/usr/bin/env python3
"""Builds the debugger for SPIR-V that upstream's tests of debug information use.

    python3 tools/upstream/debugger.py --source target/upstream/slang --out target/upstream/debugger

The program is `spirv-debug` in the folder, for the option `--spirv-debug` of `slag-conformance`.
The source is a clone that `tools/upstream/fetch.py` makes.
CMake, Ninja and a C++ compiler are needed.
"""

import argparse
import pathlib
import shutil

import shared


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--source", type=pathlib.Path, required=True, help="clone of shader-slang/slang")
    parser.add_argument("--out", type=pathlib.Path, required=True, help="folder for the program")
    parser.add_argument("--jobs", type=int, default=4)
    options = parser.parse_args()
    build = shared.Build(options.source, options.out, "debugger")
    if build.is_done():
        return
    build.copy(["external/stb", "tools/spvdb"], ["nlohmann-json", "spirv-headers"])
    build.make(shared.HERE / "debugger", "spirv-debug", options.jobs, f"-DUPSTREAM={build.tree}")
    program = shutil.copy2(build.build / "spirv-debug", build.out / "spirv-debug")
    build.finish()
    print(program)


if __name__ == "__main__":
    main()
