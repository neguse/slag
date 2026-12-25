#!/usr/bin/env python3
"""Gets the validators of the versions that upstream uses: those for SPIR-V and GLSL are built, the compiler for HLSL is fetched.

    python3 tools/upstream/validators.py --source target/upstream/slang --out target/upstream/validators

The folder `bin` then holds `spirv-val`, `spirv-dis`, `glslangValidator`, `dxc` and `dxv`.
The last two are only published for Linux on x86_64.
The source is a clone that `tools/upstream/fetch.py` makes.
CMake, Ninja and a C++ compiler are needed.
"""

import argparse
import pathlib
import platform
import re
import shutil
import subprocess

import shared

DXC = "https://github.com/microsoft/DirectXShaderCompiler/releases/download"


def fetch_dxc(source, revision, target):
    """Fetches the release that upstream names in the files for its own build."""
    command = ["git", "-C", str(source), "show", f"{revision}:cmake/FetchDXC.cmake"]
    text = subprocess.run(command, capture_output=True, text=True, check=True).stdout
    names = ["version_tag", "linux_release_date", "linux_arch_suffix", "linux_sha256"]
    tag, date, machine, digest = (re.search(rf'set\(_dxc_{name}\s+"([^"]+)"', text)[1] for name in names)
    shared.fetch(f"{DXC}/{tag}/linux_dxc_{date}.{machine}.tar.gz", digest, target)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--source", type=pathlib.Path, required=True, help="clone of shader-slang/slang")
    parser.add_argument("--out", type=pathlib.Path, required=True, help="folder for the programs")
    parser.add_argument("--jobs", type=int, default=4)
    options = parser.parse_args()
    build = shared.Build(options.source, options.out, "validators")
    if build.is_done():
        return
    build.copy([], ["glslang", "spirv-headers", "spirv-tools"])
    build.make(shared.HERE / "validators", "validators", options.jobs, f"-DUPSTREAM={build.tree}")
    programs = build.out / "bin"
    programs.mkdir(exist_ok=True)
    for name in ["spirv-val", "spirv-dis"]:
        shutil.copy2(build.build / "spirv-tools" / "tools" / name, programs)
    shutil.copy2(build.build / "glslang" / "StandAlone" / "glslang", programs / "glslangValidator")
    if (platform.system(), platform.machine()) == ("Linux", "x86_64"):
        # The programs find their libraries by the folder beside their own.
        fetch_dxc(options.source, build.revision, build.out / "dxc")
        for name in ["dxc", "dxv"]:
            (programs / name).unlink(missing_ok=True)
            (programs / name).symlink_to(build.out / "dxc" / "bin" / name)
    build.finish()
    print(programs)


if __name__ == "__main__":
    main()
