#!/usr/bin/env python3
"""Fetches Tint, the compiler that reads WGSL in Chrome, so that no browser is needed to know what browsers accept.

    python3 tools/upstream/tint.py target/upstream/tint

Google builds it every night together with Dawn, the implementation of WebGPU that it belongs to.
`conformance/pinned.tsv` names one of these nights, the revision of Dawn and the digests of the archives.
The program allows every feature of the language, also those that no browser has switched on yet, and nothing on its command line changes that.
So a night fits only when it knows no feature that would hide a mistake from us.
Since `unrestricted_aliasing`, for example, it no longer sees that a function gets two pointers to one variable, which browsers refuse.
"""

import argparse
import pathlib
import sys

import shared

DAWN = "https://github.com/google/dawn/releases/download/v{version}/{name}.tar.gz"
# What the machines are called on which Google builds.
SYSTEMS = {"linux-x86_64": "ubuntu-latest", "macos-aarch64": "macos-latest", "windows-x86_64": "windows-latest"}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("out", type=pathlib.Path, help="folder for the program")
    out = parser.parse_args().out.resolve()
    pinned, system = shared.pinned(), shared.system()
    if system not in SYSTEMS:
        sys.exit(f"no Tint is pinned for {system}")
    name = f"Dawn-{pinned['tint-revision']}-{SYSTEMS[system]}-Release"
    address = DAWN.format(version=pinned["tint"], name=name)
    program = out / f"tint{shared.EXE}"
    shared.keep(address, pinned[f"tint-{system}"], f"{name}/bin/tint{shared.EXE}", program)
    program.chmod(0o755)


if __name__ == "__main__":
    main()
