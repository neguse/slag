"""What the tools in this folder share: the pinned revisions, and building a part of upstream."""

import hashlib
import pathlib
import platform
import shutil
import subprocess
import sys
import tarfile
import urllib.request
import zipfile

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent

# The submodules that the parts need. The others are large.
SUBMODULES = [
    "cmark",
    "fast_float",
    "glslang",
    "lua",
    "lz4",
    "mimalloc",
    "miniz",
    "nlohmann-json",
    "spirv-headers",
    "spirv-tools",
    "unordered_dense",
    "vulkan",
]


SYSTEMS = {"Darwin": "macos", "Linux": "linux", "Windows": "windows"}
MACHINES = {"arm64": "aarch64", "aarch64": "aarch64", "x86_64": "x86_64", "AMD64": "x86_64"}
# What the names of programs end in.
EXE = ".exe" if platform.system() == "Windows" else ""


def system():
    """The name of this machine in the keys of the digests."""
    return f"{SYSTEMS.get(platform.system())}-{MACHINES.get(platform.machine())}"


def pinned():
    lines = (ROOT / "conformance" / "pinned.tsv").read_text().splitlines()
    return dict(line.split("\t") for line in lines)


def run(*command):
    """Runs a program, whose output is only of interest when it fails."""
    words = [str(word) for word in command]
    done = subprocess.run(words, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    if done.returncode != 0:
        sys.exit(done.stdout.decode(errors="replace") + f"failed: {' '.join(words)}")


def download(address, digest, archive):
    """Fetches an archive. The digest says that it is the right one."""
    archive.parent.mkdir(parents=True, exist_ok=True)
    with urllib.request.urlopen(address) as source:
        archive.write_bytes(source.read())
    found = hashlib.sha256(archive.read_bytes()).hexdigest()
    if found != digest:
        sys.exit(f"{archive} has the digest {found}, but {digest} is wanted")


def take(archive, member, target):
    """Takes one file out of an archive and leaves the others there."""
    if zipfile.is_zipfile(archive):
        with zipfile.ZipFile(archive) as files:
            target.write_bytes(files.read(member))
    else:
        with tarfile.open(archive) as files:
            target.write_bytes(files.extractfile(member).read())


def keep(address, digest, member, target):
    """Fetches an archive for one file in it, unless that file is there already."""
    # Tells of which archive the file is.
    mark = target.with_name(f"{target.stem}.txt")
    if not (target.exists() and mark.exists() and mark.read_text() == digest):
        archive = target.parent / address.rpartition("/")[2]
        download(address, digest, archive)
        take(archive, member, target)
        archive.unlink()
        mark.write_text(digest)
    print(target)


def fetch(address, digest, target):
    """Fetches an archive and unpacks it into a folder of its own."""
    archive = target.parent / address.rpartition("/")[2]
    download(address, digest, archive)
    partial = target.with_suffix(".partial")
    shutil.rmtree(partial, ignore_errors=True)
    partial.mkdir()
    subprocess.run(["tar", "-xf", str(archive), "-C", str(partial)], check=True)
    # What is there may be from another version.
    shutil.rmtree(target, ignore_errors=True)
    partial.rename(target)
    archive.unlink()


def unpack(repository, revision, folders, target):
    target.mkdir(parents=True, exist_ok=True)
    command = ["git", "-C", str(repository), "archive", "--format=tar", revision, *folders]
    archive = subprocess.Popen(command, stdout=subprocess.PIPE)
    subprocess.run(["tar", "-xf", "-", "-C", str(target)], stdin=archive.stdout, check=True)
    if archive.wait() != 0:
        sys.exit(f"cannot unpack {revision} of {repository}")


def revision_of(repository, revision, path):
    """The revision of a submodule."""
    command = ["git", "-C", str(repository), "ls-tree", revision, path]
    return subprocess.run(command, capture_output=True, text=True, check=True).stdout.split()[2]


class Build:
    """Builds something from a copy of upstream, because upstream's own build changes files of its sources.

    A second call finds that the result is there already.
    """

    def __init__(self, source, out, tool):
        self.revision = pinned()["slang"]
        self.source = source
        self.out = out.resolve()
        self.tree = self.out / "source"
        self.build = self.out / "build"
        files = [HERE / "shared.py", HERE / f"{tool}.py", *sorted((HERE / tool).iterdir())]
        content = self.revision.encode() + b"".join(file.read_bytes() for file in files)
        self.made_from = hashlib.sha256(content).hexdigest()
        self.mark = self.out / "made-from.txt"

    def is_done(self):
        return self.mark.exists() and self.mark.read_text() == self.made_from

    def copy(self, folders, submodules):
        """Copies what the build needs. A folder that is there already may be left from a build that was stopped."""
        self.clean()
        if folders:
            unpack(self.source, self.revision, folders, self.tree)
        for name in submodules:
            path = f"external/{name}"
            revision = revision_of(self.source, self.revision, path)
            unpack(self.source / path, revision, [], self.tree / path)

    def make(self, folder, target, jobs, *options):
        run("cmake", "-S", folder, "-B", self.build, "-G", "Ninja", "-DCMAKE_BUILD_TYPE=Release", *options)
        run("cmake", "--build", self.build, "--target", target, "--parallel", jobs)

    def clean(self):
        for folder in [self.tree, self.build]:
            if folder.exists():
                shutil.rmtree(folder)

    def finish(self):
        self.clean()
        self.mark.write_text(self.made_from)
