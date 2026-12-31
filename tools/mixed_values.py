"""Makes programs of parts of upstream's compute tests, and compares what they compute.

    python3 tools/mixed_values.py [--slagc <path>] [--slangc <path>] [--programs <number>] [--first <number>] [--keep <folder>]

`tools/mixed.py` makes the programs and shows whether slag accepts them. This tool shows whether it understands them as upstream does.
Slag's interpreter runs both the program and the HLSL that upstream makes of it, with the buffers that belong to the test.
The start is always a test for which both give the same.

Many changes leave something without a value, and then the compilers have nothing to agree on.
So a second build shows which results depend on that: `SLAG_UNSET=1 cargo build -p slag-cli`, whose slagc has to be beside the usual one with the name `slagc-unset`.
What the compilers say about such places shows the rest.
With VULKAN_RUN, the program of `tools/vulkan-run.c`, the SPIR-V that upstream makes runs too, on the driver VULKAN_DRIVER. Where upstream disagrees with itself, nobody can tell that slag is wrong.
`cargo build -p slag-syntax --example parts` and `cargo build -p slag-conformance` make what else has to be there.

Upstream's tests are in the folder SLANG_SOURCE, and its compiler is in the folder SLANG_BIN if no other is given.
A number stands for the same programs on every machine.
The exit code is 1 when values differ and nothing explains it, or when only slag does not come to an end.
"""

import json
import math
import os
import pathlib
import re
import struct
import subprocess
import sys
import tempfile

import mixed

# An end of a run takes much less. Endless loops are common here.
LONGEST = 15
# The numbers of messages about variables that nothing has set, as in `crates/slag/src/told.rs`, and about functions that end without a result.
UNSET = {f"E{number}" for number in (41010, 41015, 41016, 41017, 41018, 41035)}
# The interpreter's own numbers, and those for what stops a program while it runs. With one of them, a change has made a parameter that the test has no buffer for.
WHILE_RUNNING = ("S03", "E52")
UNBOUND = "E52013"


def numbers(said):
    return set(re.findall(r"(?m)^(?:error|warning)\[(\w+)\]", said))


def loops(code):
    """How many loops a program in HLSL has."""
    return len(re.findall(r"\b(?:for|while|do)\b", re.sub(r"//.*", "", code)))


class Lab:
    """The compilers, and what the tests run with."""

    def __init__(self, args):
        self.slagc, self.slangc = args.slagc.resolve(), args.slangc
        self.unset = self.slagc.with_name("slagc-unset")
        if not self.unset.exists():
            sys.exit(f"there is no {self.unset}. `SLAG_UNSET=1 cargo build -p slag-cli` makes it")
        source = pathlib.Path(os.environ["SLANG_SOURCE"])
        judge = self.slagc.with_name("slag-conformance")
        said = subprocess.run([str(judge), "jobs", "--source", str(source)], capture_output=True, text=True, check=True).stdout
        self.jobs = {}
        for one in re.split(r"(?m)^test ", said)[1:]:
            path, job = one.split("\n", 1)
            # A test runs in several ways, mostly with the same buffers. Other things than these would need names of the program.
            if all(line.split(" ")[0] in ("slag-job", "entry", "dispatch", "buffer") for line in job.splitlines()):
                self.jobs.setdefault(str(source / path), job)
        # What is said about the tests themselves.
        self.said = {}

    def run(self, slagc, path, job, near=()):
        """How a program ends, what is said about it, and the type and the words of each buffer that it writes."""
        at = path.with_name(path.name + ".job")
        at.write_text(job)
        entry = re.search(r"(?m)^entry (\S+)", job)[1]
        words = [slagc, path, *near, "-entry", entry, "-stage", "compute", "-matrix-layout-row-major", "-run", at]
        how, said = mixed.ask(*words, seconds=LONGEST)
        first = re.search(r"(?m)^error\[(\w+)\]", said)
        if how == "refuses" and first and first[1].startswith(WHILE_RUNNING):
            how = "stops"
        found = re.findall(r"(?m)^output (\S+) (\S+) ?(.*)$", said)
        return how, said, {name: (ty, words.split()) for name, ty, words in found}

    def judge(self, path, test):
        """How the values of a program compare, in capitals if slag is wrong, and a note. Then what both compilers say about it.

        The first is nothing if slag refuses it, and starts with a dash if there is nothing to compare with."""
        # Modules are looked for beside the test.
        near, job = ("-I", pathlib.Path(test).parent), self.jobs[test]
        how, said, ours = self.run(self.slagc, path, job, near)
        if how == "refuses" or how == "stops" and UNBOUND in numbers(said):
            return None, "", said
        if how not in ("accepts", "stops", "does not end"):
            return f"SLAG {how.upper()}", mixed.first_error(said), said
        hlsl = path.with_suffix(".hlsl")
        entry = re.search(r"(?m)^entry (\S+)", job)[1]
        words = [*near, "-target", "hlsl", "-entry", entry, "-stage", "compute", "-matrix-layout-row-major"]
        answer, told = mixed.ask(self.slangc, path, *words, "-line-directive-mode", "none", "-o", hlsl)
        said += told
        if answer != "accepts" or not hlsl.exists():
            return f"- upstream {answer} one", "", said
        code = hlsl.read_text(encoding="latin-1")
        other, why, theirs = self.run(self.slagc, hlsl, renamed(job, code))
        if other == "refuses":
            return "- upstream's code cannot be read", mixed.first_error(why), said
        if how != other:
            if how == "does not end":
                # The interpreter runs what the program says. A target only gets the loops that do something, and nobody writes out one without an end.
                mine = path.with_name(path.stem + ".own.hlsl")
                if mixed.ask(self.slagc, path, *words, "-o", mine)[0] == "refuses":
                    return "slag refuses to write out a loop without an end", "", said
                text = mine.read_text(encoding="latin-1")
                if loops(text) > loops(code) or self.run(self.slagc, mine, renamed(job, text))[0] == "accepts":
                    return "a compiler leaves out a loop without an end", "", said
            return f"SLAG {how.upper()}, AND UPSTREAM'S CODE {other.upper()}", mixed.first_error(said if how == "stops" else why), said
        if how != "accepts":
            return f"both {'stop' if how == 'stops' else 'do not end'}", "", said
        pairs = matching(path.read_text(encoding="latin-1"), ours, theirs)
        if pairs:
            different = [(a, b) for a, b in pairs if not is_alike(a, b)]
            if not different:
                return "the same values", "", said
            ours_depend = self.run(self.unset, path, job, near)[2] != ours
            theirs_depend = self.run(self.unset, hlsl, renamed(job, code))[2] != theirs
            if theirs_depend:
                return "upstream's code reads what nothing has set", "", said
            if numbers(said) & UNSET - self.said.get(test, set()):
                return "the program reads what nothing has set, and a compiler says so", "", said
            third = self.of_spirv(path, job, near)
            if third is not None:
                other = {name: (ty, third.get(name, [])[: len(words)]) for name, (ty, words) in ours.items()}
                if all(is_alike(ours[name], other[name]) for name in ours if name in third):
                    return "upstream's SPIR-V has the values of slag, and its HLSL others", "", said
                if not all(is_alike(a, b) for a, b in matching(path.read_text(encoding="latin-1"), other, theirs)):
                    return "upstream's HLSL and SPIR-V have different values, and slag others", "", said
            kind = "SLAG READS WHAT NOTHING HAS SET, AND UPSTREAM'S CODE DOES NOT" if ours_depend else "OTHER VALUES"
            return kind, pathlib.Path(test).name, said
        return "no values", "", said

    def of_spirv(self, path, job, near):
        """The words of each buffer that upstream's SPIR-V leaves behind on the driver of VULKAN_DRIVER, or nothing if it does not get that far."""
        run, driver = os.environ.get("VULKAN_RUN"), os.environ.get("VULKAN_DRIVER", "").split(os.pathsep)[0]
        if not run:
            return None
        module, about, plan = (path.with_name(f"{path.stem}.upstream.{ending}") for ending in ("spv", "json", "plan"))
        entry = re.search(r"(?m)^entry (\S+)", job)[1]
        # The buffers have to look like those of HLSL, because the job says what is in them.
        layout = ("-matrix-layout-row-major", "-fvk-use-scalar-layout")
        words = [self.slangc, path, *near, "-target", "spirv", "-entry", entry, "-stage", "compute", *layout, "-o", module, "-reflection-json", about]
        if mixed.ask(*words)[0] != "accepts":
            return None
        places = {p["name"]: p.get("binding", {}) for p in json.loads(about.read_text())["parameters"]}
        lines, bound = [], []
        for command, *words in map(str.split, job.splitlines()):
            if command == "dispatch":
                groups = words
            if command == "buffer":
                name, stride, count, *_ = words
                data = b"".join(int(word, 16).to_bytes(4, "little") for word in words[6:])
                lines.append(f"buffer {name} {max(int(stride) * int(count), len(data), 4)} {data.hex()}".rstrip())
                if places.get(name, {}).get("kind") == "descriptorTableSlot":
                    bound.append((name, f"set job {places[name].get('space', 0)} {places[name]['index']} 0 {name}"))
        lines += [f"program module {module}", f"compute job module {' '.join(groups)}", *(line for _, line in bound), "run job"]
        plan.write_text("\n".join([*lines, *(f"show {name}" for name, _ in bound)]) + "\n")
        how, said = mixed.ask(run, plan, *filter(None, [driver]), seconds=LONGEST)
        if how != "accepts":
            return None
        shown = re.findall(r"(?m)^(\S+) ([0-9a-f]+)$", said)
        return {name: [f"{int.from_bytes(bytes.fromhex(data[i : i + 8]), 'little'):x}" for i in range(0, len(data), 8)] for name, data in shown}

    def is_right(self, source):
        if source.path not in self.jobs:
            return False
        with tempfile.TemporaryDirectory() as folder:
            path = pathlib.Path(folder) / "test.slang"
            path.write_bytes(source.text.encode("latin-1"))
            kind, _, said = self.judge(path, source.path)
        self.said[source.path] = numbers(said)
        return kind == "the same values"

    def compare(self, mixer, folder, number):
        """What kind of answer the programs of a number give, and a note about it."""
        last = "slag refuses all"
        for (source, text), _ in zip(mixer.programs(number), range(mixed.TRIES)):
            kind, note, _ = self.judge(mixed.kept(folder, number, source, text), source.path)
            if kind and not kind.startswith("- "):
                return number, kind, note
            last = kind[2:] if kind else last
        return number, last, ""


def renamed(job, hlsl):
    """A job for HLSL, where names can have a number at the end. What the code does not use is not there."""
    out = []
    for line in job.splitlines():
        kind, name, *rest = line.split(" ")
        if kind == "buffer":
            found = re.search(rf"\b{re.escape(name)}(?:_\d+)?\b", hlsl)
            if not found:
                continue
            line = " ".join([kind, found[0], *rest])
        out.append(line)
    return "\n".join(out) + "\n"


def matching(text, ours, theirs):
    """The buffers as both have left them, as far as the program decides about what is in them."""
    interfaces = {*re.findall(r"\binterface\s+(\w+)", text), *re.findall(r"\bI[A-Z]\w*", text)}
    found = []
    for name, words in ours.items():
        other = next((w for n, w in theirs.items() if re.fullmatch(re.escape(name) + r"_\d+", n)), None)
        element = re.search(rf"Buffer\s*<\s*(?:some\s+|dyn\s+)?(\w+)\s*>\s*{re.escape(name)}\b", text)
        # The number of a type in a value of an interface is up to the compiler.
        if other and not (element and element[1] in interfaces):
            found.append((words, other))
    return found


def is_alike(ours, theirs):
    """Whether the words are the same, or numbers that the same steps give in another order."""
    (ty, ours), (_, theirs) = ours, theirs
    number = lambda word: struct.unpack("f", struct.pack("I", int(word, 16)))[0]
    greatest = max((abs(x) for x in map(number, theirs) if abs(x) < 1e30), default=0)

    def is_near(a, b):
        x, y = number(a), number(b)
        low, high = sorted((int(a, 16), int(b, 16)))
        # Numbers with a fraction, of which a program only keeps the part before the point.
        if ty not in ("float", "-") or a == b:
            return a == b or low > 64 and high - low <= 2
        size = max(abs(x), abs(y))
        # A small integer looks like a tiny float, for which nothing is near.
        is_float = math.isfinite(size) and size > 1e-30
        return x == y or math.isnan(x) and math.isnan(y) or is_float and abs(x - y) <= max(1e-3 * size, 1e-5 * greatest)

    return len(ours) == len(theirs) and all(map(is_near, ours, theirs))


def main():
    parser = mixed.options(__doc__)
    args = parser.parse_args()
    if not args.slangc or "SLANG_SOURCE" not in os.environ:
        parser.error("SLANG_BIN and SLANG_SOURCE have to say where upstream's compiler and its tests are")
    lab = Lab(args)
    mixer = mixed.Mixer(mixed.apart(args.slagc, sorted(lab.jobs)), lab.is_right)
    return mixed.work(args, lambda folder, number: lab.compare(mixer, folder, number))


if __name__ == "__main__":
    sys.exit(main())
