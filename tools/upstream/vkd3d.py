#!/usr/bin/env python3
"""Builds a program that runs DXIL where there is no Windows, from `tools/d3d12-run.c` and vkd3d.

    python3 tools/upstream/vkd3d.py --source target/upstream/slang --out target/upstream/vkd3d

The program is `d3d12-run` in the folder, for the option `--direct3d-run` of `slag-conformance`.
vkd3d stands in for Direct3D 12. It translates DXIL to SPIR-V and hands that to a driver for Vulkan.
Only the tests use it, and nothing of it is a part of slag.
The source is a clone that `tools/upstream/fetch.py` makes. The headers of Vulkan and SPIR-V come from there.
`conformance/pinned.tsv` names the version of vkd3d and the digest of its archive.
A C compiler is needed.
"""

import argparse
import concurrent.futures
import hashlib
import pathlib
import shutil

import shared

ARCHIVE = "https://dl.winehq.org/vkd3d/source/vkd3d-{version}.tar.xz"
OWN = shared.HERE / "vkd3d"
RUNNER = shared.ROOT / "tools" / "d3d12-run.c"
# The files in `libs`. The others compile HLSL.
FOLDERS = ["vkd3d-common", "vkd3d", "vkd3d-utils"]
TRANSLATOR = "checksum d3d_asm d3dbc dxbc dxil glsl ir msl spirv tpf vkd3d_shader_main".split()


def build_library(out, external, jobs):
    """Makes the library `libvkd3d.a` and the folder `include`. A second call finds that they are there already."""
    pinned = shared.pinned()
    digest, version = pinned["vkd3d-source"], pinned["vkd3d"]
    own = [shared.HERE / "vkd3d.py", *sorted(OWN.iterdir())]
    made_from = hashlib.sha256(digest.encode() + b"".join(file.read_bytes() for file in own)).hexdigest()
    mark, library = out / "made-from.txt", out / "libvkd3d.a"
    if mark.exists() and mark.read_text() == made_from:
        return library
    tree, build = out / "source", out / "build"
    for folder in [tree, build, out / "include"]:
        shutil.rmtree(folder, ignore_errors=True)
    shared.fetch(ARCHIVE.format(version=version), digest, tree)
    build.mkdir()
    root = tree / f"vkd3d-{version}"
    libs = root / "libs"
    files = [file for folder in FOLDERS for file in sorted((libs / folder).glob("*.c"))]
    files += [libs / "vkd3d-shader" / f"{name}.c" for name in TRANSLATOR]
    folders = [OWN, root / "include", root / "include/private", libs / "vkd3d", libs / "vkd3d-shader"]
    folders += [external / "vulkan/include", external / "spirv-headers/include"]
    words = ["cc", "-std=gnu11", "-O2", "-w", "-DLIBVKD3D_SOURCE", "-DLIBVKD3D_SHADER_SOURCE", "-DLIBVKD3D_UTILS_SOURCE"]
    words += [f'-DPACKAGE_VERSION="{version}"', *(f"-I{folder}" for folder in folders)]

    def compile(file):
        result = build / f"{file.stem}.o"
        # The device is the one file that calls it.
        without = ["-Dvkd3d_uav_clear_state_init=without_clears"] if file.name == "device.c" else []
        shared.run(*words, *without, "-c", file, "-o", result)
        return result

    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        objects = list(pool.map(compile, [*files, OWN / "none.c"]))
    library.unlink(missing_ok=True)
    shared.run("ar", "rcs", library, *objects)
    (out / "include").mkdir()
    for file in (root / "include").glob("*.h"):
        shutil.copy2(file, out / "include")
    for folder in [tree, build]:
        shutil.rmtree(folder)
    mark.write_text(made_from)
    return library


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--source", type=pathlib.Path, required=True, help="clone of shader-slang/slang")
    parser.add_argument("--out", type=pathlib.Path, required=True, help="folder for the program")
    parser.add_argument("--jobs", type=int, default=4)
    options = parser.parse_args()
    out, external = options.out.resolve(), options.source.resolve() / "external"
    library = build_library(out, external, options.jobs)
    program = out / "d3d12-run"
    if not program.exists() or program.stat().st_mtime < max(file.stat().st_mtime for file in [RUNNER, library]):
        folders = ["-isystem", out / "include", "-isystem", external / "vulkan/include"]
        shared.run("cc", "-std=gnu11", "-O2", *folders, RUNNER, library, "-lpthread", "-ldl", "-lm", "-o", program)
        print(program)


if __name__ == "__main__":
    main()
