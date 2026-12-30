#!/usr/bin/env python3
"""Fetches Android's own loader and C library, so that Linux can try out a library for Android without a device.

    python3 tools/upstream/android.py target/upstream/android

The Android project publishes them as the package `com.android.runtime`, which is a part of every device.
`linker64` is a program that starts others: `LD_LIBRARY_PATH=target/upstream/android target/upstream/android/linker64 /full/path/to/program`.
`conformance/pinned.tsv` names the revision and the digests.
A second call costs nothing.
"""

import argparse
import base64
import os
import pathlib
import shutil
import sys
import tempfile
import zipfile

import shared

# The server gives files only as text.
ADDRESS = (
    "https://android.googlesource.com/platform/prebuilts/runtime/+/{version}"
    "/mainline/runtime/apex/com.android.runtime-{machine}.apex?format=TEXT"
)
MACHINES = {"linux-x86_64": "x86_64", "linux-aarch64": "arm64"}
# What a program needs that is written in C.
FILES = ["bin/linker64", "lib64/ld-android.so", "lib64/bionic/libc.so", "lib64/bionic/libdl.so", "lib64/bionic/libm.so"]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("out", type=pathlib.Path, help="folder for the loader and the libraries")
    out = parser.parse_args().out.resolve()
    pinned, system = shared.pinned(), shared.system()
    if system not in MACHINES:
        sys.exit(f"Android's loader runs on Linux, and not on {system}")
    digest = pinned[f"android-runtime-{system}"]
    mark = out / "made-from.txt"
    if not (mark.exists() and mark.read_text() == digest):
        # Some systems keep it where only administrators look.
        debugfs = shutil.which("debugfs", path=f"{os.environ['PATH']}:/usr/sbin:/sbin")
        if not debugfs:
            sys.exit("the package holds an image of a file system, and `debugfs` of e2fsprogs is needed to read it")
        shutil.rmtree(out, ignore_errors=True)
        out.mkdir(parents=True)
        with tempfile.TemporaryDirectory() as folder:
            folder = pathlib.Path(folder)
            text, package = folder / "text", folder / "package"
            shared.download(ADDRESS.format(version=pinned["android-runtime"], machine=MACHINES[system]), digest, text)
            package.write_bytes(base64.b64decode(text.read_bytes()))
            with zipfile.ZipFile(package) as files:
                image = files.extract("apex_payload.img", folder)
            for file in FILES:
                to = out / pathlib.PurePath(file).name
                # Mounting the image would need the rights of an administrator.
                shared.run(debugfs, "-R", f"dump /{file} {to}", image)
                if not to.exists() or to.stat().st_size == 0:
                    sys.exit(f"the package of Android has no {file}")
                to.chmod(0o755)
        mark.write_text(digest)
    print(out)


if __name__ == "__main__":
    main()
