#!/usr/bin/env python3
"""Fetches what the tests need of upstream: the sources and the specification at the pinned revisions, and the released compiler.

    python3 tools/upstream/fetch.py target/upstream

It prints the variables that `slag-conformance` reads.
What is there already is kept, so a second call costs nothing.
"""

import hashlib
import pathlib
import platform
import shutil
import subprocess
import sys
import urllib.request

import shared

HOST = "https://github.com/shader-slang"
SYSTEMS = {"Darwin": "macos", "Linux": "linux"}
MACHINES = {"arm64": "aarch64", "aarch64": "aarch64", "x86_64": "x86_64"}


def git(folder, *words):
    subprocess.run(["git", "-C", str(folder), *words], check=True)


def sources(name, revision, parts, target):
    """Fetches one revision and nothing of its history."""
    mark = "fetched/" + hashlib.sha256(" ".join([revision, *parts]).encode()).hexdigest()[:16]
    has_all = target.exists() and subprocess.run(
        ["git", "-C", str(target), "rev-parse", "--verify", "--quiet", f"refs/tags/{mark}"],
        stdout=subprocess.DEVNULL,
    ).returncode == 0
    if has_all:
        return
    target.mkdir(parents=True, exist_ok=True)
    git(target, "init", "--quiet")
    git(target, "fetch", "--quiet", "--depth", "1", f"{HOST}/{name}", revision)
    git(target, "checkout", "--quiet", "--force", "FETCH_HEAD")
    if parts:
        paths = [f"external/{part}" for part in parts]
        git(target, "submodule", "--quiet", "update", "--init", "--depth", "1", *paths)
    # Set last, so that a fetch that was stopped is started again.
    git(target, "tag", "--force", mark)


def release(version, digests, target):
    """Fetches the compiler for this machine. The digest makes sure that it is the one that all numbers come from."""
    system = f"{SYSTEMS.get(platform.system())}-{MACHINES.get(platform.machine())}"
    digest = digests.get(f"release-{system}")
    if not digest:
        print(f"no compiler of upstream is pinned for {system}", file=sys.stderr)
        return False
    if (target / "bin" / "slangc").exists():
        return True
    name = f"slang-{version}-{system}.tar.gz"
    archive = target.parent / name
    target.parent.mkdir(parents=True, exist_ok=True)
    with urllib.request.urlopen(f"{HOST}/slang/releases/download/v{version}/{name}") as source:
        archive.write_bytes(source.read())
    found = hashlib.sha256(archive.read_bytes()).hexdigest()
    if found != digest:
        sys.exit(f"{archive} has the digest {found}, but {digest} is pinned")
    partial = target.with_suffix(".partial")
    shutil.rmtree(partial, ignore_errors=True)
    partial.mkdir()
    subprocess.run(["tar", "-xzf", str(archive), "-C", str(partial)], check=True)
    partial.rename(target)
    archive.unlink()
    return True


def main():
    if len(sys.argv) != 2 or sys.argv[1].startswith("-"):
        sys.exit(__doc__)
    out = pathlib.Path(sys.argv[1]).resolve()
    pinned = shared.pinned()
    sources("slang", pinned["slang"], shared.SUBMODULES, out / "slang")
    sources("spec", pinned["spec"], [], out / "spec")
    print(f"SLANG_SOURCE={out / 'slang'}")
    print(f"SLANG_SPEC={out / 'spec'}")
    if release(pinned["release"], pinned, out / "release"):
        print(f"SLANG_BIN={out / 'release' / 'bin'}")


if __name__ == "__main__":
    main()
