#!/usr/bin/env python3
"""Fetches drivers for Vulkan that need no installation, so that shaders can run on machines without one.

    python3 tools/upstream/drivers.py target/upstream/drivers

- `swiftshader` computes on the processor. Chrome comes with it, so it is taken out of the release of Chrome that Google makes for tests.
- `moltenvk` translates shaders to Metal's language and runs them on the GPU of a Mac.

`conformance/pinned.tsv` names the versions and the digests of the archives.
Only the libraries stay, and a second call costs nothing.
"""

import argparse
import pathlib
import sys

import shared

CHROME = "https://storage.googleapis.com/chrome-for-testing-public/{version}"
MOLTENVK = "https://github.com/KhronosGroup/MoltenVK/releases/download/v{version}/MoltenVK-macos.tar"
# For each driver, where its archive is for each system, and where the library lies in there.
DRIVERS = {
    "swiftshader": {
        "linux-x86_64": (
            f"{CHROME}/linux64/chrome-headless-shell-linux64.zip",
            "chrome-headless-shell-linux64/libvk_swiftshader.so",
        ),
        "macos-aarch64": (
            f"{CHROME}/mac-arm64/chrome-headless-shell-mac-arm64.zip",
            "chrome-headless-shell-mac-arm64/libvk_swiftshader.dylib",
        ),
    },
    "moltenvk": {
        "macos-aarch64": (MOLTENVK, "MoltenVK/MoltenVK/dynamic/dylib/macOS/libMoltenVK.dylib"),
    },
}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("out", type=pathlib.Path, help="folder for the libraries")
    out = parser.parse_args().out.resolve()
    pinned, system = shared.pinned(), shared.system()
    for name, systems in DRIVERS.items():
        if system not in systems:
            print(f"no {name} is pinned for {system}", file=sys.stderr)
            continue
        address, member = systems[system]
        digest = pinned[f"{name}-{system}"]
        library = out / f"{name}{pathlib.PurePath(member).suffix}"
        # Tells of which archive the library is.
        mark = out / f"{name}.txt"
        if not (library.exists() and mark.exists() and mark.read_text() == digest):
            archive = out / address.rpartition("/")[2]
            shared.download(address.format(version=pinned[name]), digest, archive)
            shared.take(archive, member, library)
            archive.unlink()
            mark.write_text(digest)
        print(library)


if __name__ == "__main__":
    main()
