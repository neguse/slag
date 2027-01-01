"""Makes programs of parts of upstream's compute tests, and compares what they compute.

    python3 tools/mixed_values.py [--slagc <path>] [--slangc <path>] [--programs <number>] [--first <number>] [--keep <folder>]

`tools/mixed.py` makes the programs and shows whether slag accepts them. This tool shows whether it understands them as upstream does.
Slag's interpreter runs both the program and the HLSL that upstream makes of it, with the buffers that belong to the test.
The start is always a test for which both give the same.

Most programs that differ are no mistake of slag: a change can leave something open that the program has to decide, and upstream has its own mistakes.
So this tool runs such a program in other ways, and changes it once more with `tools/other_words.py`, until something shows the reason.
A reason has to cover every word that differs. Then the answer starts with `explained`.
Everything else is reported, because slag may be wrong there.

Other builds of slag decide otherwise what a program or the language leaves open.
Each is made by `cargo build -p slag-cli` with one of the variables in `BUILDS`, and has to be beside the usual one under a name like `slagc-unset`.
With VULKAN_RUN, the program of `tools/vulkan-run.c`, the SPIR-V that upstream makes runs too, on one of the drivers in VULKAN_DRIVER.
`cargo build -p slag-syntax --example parts` and `cargo build -p slag-conformance` make what else has to be there.

Upstream's tests are in the folder SLANG_SOURCE, and its compiler is in the folder SLANG_BIN if no other is given.
A number stands for the same programs on every machine.
The exit code is 1 when a program differs and nothing explains it.
"""

import dataclasses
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
import other_words

# An end of a run takes much less. Endless loops are common here.
LONGEST = 15
# The interpreter's own numbers, and those for what stops a program while it runs. With one of them, a change has made a parameter that the test has no buffer for.
WHILE_RUNNING = ("S03", "E52")
UNBOUND = "E52013"
EXPLAINED = "explained: "
# The other builds, by what stands behind the name of their slagc.
BUILDS = {"unset": ("SLAG_UNSET", "1"), "high": ("SLAG_SETTLED", "high"), "low": ("SLAG_SETTLED", "low")}
# Questions about a type whose answer can be up to the target, such as `sizeof` and `__naturalStrideOf`.
SIZES = re.compile(r"(?i)(?:size|align|alignment|stride|offset)of\b")
DERIVATIVES = re.compile(r"(?:fwd|bwd)_diff\b")
# Questions about numbers that are not finite. A program that asks them decides itself what such a number gives.
NOT_FINITE = re.compile(r"\bis(?:nan|inf|finite)\b|\b(\w+) *[!=]= *\1\b")
# The numbers for a function that can end without a result, and for a loop that upstream gives up to unroll.
NO_RESULT, NOT_UNROLLED = "E41010", "E40020"
# What slag and upstream take for the same in other words, and the words for it.
SAME = {
    other_words.parameters: "without words before its parameters",
    other_words.defaults: "without conversions to 'bool' in defaults of generic parameters",
    other_words.assignments: "with values that all have a derivative",
    other_words.structs: "with structs that have a field of each type that they take",
    other_words.statics: "with 'static' for 'static const'",
    other_words.forwards: "with derivatives forwards",
}
# What upstream does instead of what the program says.
INSTEAD = {other_words.masks: "a mask of threads", other_words.discards: "a 'discard' outside of a fragment shader"}
# What must not matter, and what is wrong with a program if it does: then one side has the values of the other, or both have the same.
OPEN = {
    other_words.zeros: "it has no derivative there, and neither side gives a number",
    other_words.rounds: "a loop has more rounds than it says",
    other_words.sums: "the order decides in which its derivatives are added",
}


@dataclasses.dataclass(frozen=True)
class Case:
    """A program and what it runs with."""

    path: pathlib.Path
    text: str
    job: str
    # Modules are looked for beside the test.
    near: tuple

    def other(self, name, text=None, job=None):
        """The same with another text or another job."""
        path = self.path.with_name(f"{self.path.stem.split('.')[0]}.{name}.slang")
        path.write_bytes((text or self.text).encode("latin-1"))
        return Case(path, text or self.text, job or self.job, self.near)

    def entry(self):
        return re.search(r"(?m)^entry (\S+)", self.job)[1]


@dataclasses.dataclass(frozen=True)
class Answer:
    """How a program ends, what is said about it, and the type and the words of each buffer that it writes, by the name in the source."""

    how: str
    said: str = ""
    buffers: dict = dataclasses.field(default_factory=dict)


def numbers(said):
    return set(re.findall(r"(?m)^(?:error|warning)\[(\w+)\]", said))


class Lab:
    """The compilers, and the job of each program that runs as it is."""

    def __init__(self, args, jobs):
        self.slagc, self.slangc, self.jobs = args.slagc.resolve(), args.slangc, jobs
        self.unset, *self.settled = (self.slagc.with_name(f"slagc-{name}") for name in BUILDS)
        for build in self.unset, *self.settled:
            if not build.exists():
                sys.exit(f"there is no {build}, and the start of this tool says how to make it")

    def run(self, slagc, case, *options):
        """What comes out of a program in the interpreter."""
        at = case.path.with_name(case.path.name + ".job")
        at.write_text(case.job)
        words = [slagc, case.path, *case.near, "-entry", case.entry(), "-stage", "compute", "-matrix-layout-row-major", *options, "-run", at]
        how, said = mixed.ask(*words, seconds=LONGEST)
        first = re.search(r"(?m)^error\[(\w+)\]", said)
        if how == "refuses" and first and first[1].startswith(WHILE_RUNNING):
            how = "stops"
        found = re.findall(r"(?m)^output (\S+) (\S+) ?(.*)$", said)
        return Answer(how, said, {name: (ty, words.split()) for name, ty, words in found})

    def hlsl(self, compiler, case, *options):
        """How a compiler ends that makes HLSL of a program, what it says, and the program in HLSL."""
        path = case.path.with_suffix(".hlsl")
        path.unlink(missing_ok=True)
        words = [case.path, *case.near, "-target", "hlsl", "-entry", case.entry(), "-stage", "compute", "-matrix-layout-row-major"]
        how, said = mixed.ask(compiler, *words, *options, "-o", path)
        if how != "accepts" or not path.exists():
            return how, said, None
        code = path.read_text(encoding="latin-1")
        return how, said, Case(path, code, renamed(case.job, code), ())

    def of_hlsl(self, slagc, case, hlsl):
        """What comes out of the HLSL of a program."""
        answer = self.run(slagc, hlsl)
        names = {new: old for old, new in zip(buffers_in(case.job), buffers_in(case.job, hlsl.text)) if new}
        return dataclasses.replace(answer, buffers={names.get(name, name): words for name, words in answer.buffers.items()})

    def theirs(self, case, *options):
        """What comes out of the HLSL that upstream makes of a program."""
        how, said, hlsl = self.hlsl(self.slangc, case, "-line-directive-mode", "none", *options)
        return self.of_hlsl(self.slagc, case, hlsl) if hlsl else Answer(how, said)

    def judge(self, path, test, is_explained=True):
        """How the values of a program compare, in capitals if slag may be wrong, and a note. Then what both compilers say about it.

        The first is nothing if slag refuses it, and starts with a dash if there is nothing to compare with.
        Without `is_explained`, nobody asks why values differ."""
        text = path.read_bytes().decode("latin-1")
        case = Case(path, text, self.jobs[test], ("-I", pathlib.Path(test).parent))
        ours = self.run(self.slagc, case)
        if ours.how == "refuses" or ours.how == "stops" and UNBOUND in numbers(ours.said):
            return None, "", ours.said
        if ours.how not in ("accepts", "stops", "does not end"):
            return f"SLAG {ours.how.upper()}", mixed.first_error(ours.said), ours.said
        how, told, hlsl = self.hlsl(self.slangc, case, "-line-directive-mode", "none")
        said = ours.said + told
        if not hlsl:
            return f"- upstream {how} one", "", said
        theirs = self.of_hlsl(self.slagc, case, hlsl)
        if theirs.how == "refuses":
            return "- upstream's code cannot be read", mixed.first_error(theirs.said), said
        if ours.how != theirs.how:
            if ours.how == "does not end" and self.loops_forever(case):
                return f"{EXPLAINED}upstream leaves out a loop without an end", "", said
            if theirs.how == "stops" and "functions call each other too deeply" in theirs.said:
                return f"{EXPLAINED}upstream's code calls itself without an end", "", said
            note = mixed.first_error(said if ours.how == "stops" else theirs.said)
            return f"SLAG {ours.how.upper()}, AND UPSTREAM'S CODE {theirs.how.upper()}", note, said
        if ours.how != "accepts":
            return f"both {'stop' if ours.how == 'stops' else 'do not end'}", "", said
        places = differing(text, ours, theirs)
        if not places:
            return "no values" if places is None else "the same values", "", said
        why = is_explained and self.reason(case, hlsl, ours, theirs, places, numbers(said))
        if why:
            return EXPLAINED + why, "", said
        values = [f"{who} {name}: {' '.join(words)}" for name in ours.buffers for who, a in (("slag    ", ours), ("upstream", theirs)) for _, words in [a.buffers.get(name, ("", []))]]
        note = "\n".join([pathlib.Path(test).name, *values])
        if places & (differing(text, ours, self.run(self.unset, case)) or set()):
            return "SLAG READS WHAT NOTHING HAS SET, AND UPSTREAM'S CODE DOES NOT", note, said
        return "OTHER VALUES, AND NOTHING EXPLAINS THEM", note, said

    def parts(self, case):
        """A program with its parts, or nothing if its text does not show them."""
        return next(iter(mixed.apart(self.slagc, [case.path])), None)

    def loops_forever(self, case):
        """Whether upstream's code does not end either, or cannot be made, as soon as each loop does something that somebody can see."""
        source = self.parts(case)
        if not source:
            return False
        trace, job = other_words.trace(source), f"{case.job}buffer {other_words.ROUNDS} 4 1 - - in 0\n"
        # Backwards, upstream also leaves out what a function writes. Forwards, it does not.
        for change in [None, *other_words.forwards(source)]:
            # A loop around the derivative stays as it is.
            kept = [c for c in trace if not change or c[1] <= change[0] or c[0] >= change[1]]
            answer = self.theirs(case.other("trace", mixed.replaced(source.text, [*kept, *filter(None, [change])]), job))
            if answer.how == "does not end" or NOT_UNROLLED in numbers(answer.said):
                return True
        return False

    def reason(self, case, hlsl, ours, theirs, places, said):
        """Why a program has other values in upstream's code, as far as anything shows it. Nothing if slag may be wrong."""

        def is_same(a, b, size=None):
            """Whether two answers have the same values, and have one for each word that differs."""
            return differing(case.text, a, b, size) == set() and all(name in a.buffers and name in b.buffers for name, _ in places)

        def moved(a, b):
            """Whether all words that differ also differ between two answers that should be the same."""
            return places <= (differing(case.text, a, b) or set())

        if moved(theirs, self.of_hlsl(self.unset, case, hlsl)):
            return "upstream's code reads what nothing has set"
        zero = case.other("zero")
        filled = self.run(self.slagc, zero, "-zero-initialize")
        if is_same(filled, self.theirs(zero, "-zero-initialize")):
            return "the program reads what nothing has set"
        if "createDynamicObject" in case.text and moved(filled, self.run(self.unset, zero, "-zero-initialize")):
            return "the program takes types by numbers that nobody has given"
        long = case.other("long", job=longer(case.job))
        far, beyond = self.run(self.slagc, long), self.theirs(long)
        if is_same(far, beyond):
            return "the program goes beyond its buffers"
        if self.is_elsewhere(long, far, beyond):
            return "upstream's code puts the fields behind a value of an interface at other places than its reflection says"
        if SIZES.search(case.text) and is_same(self.run(self.slagc, case.other("target"), "-target", "hlsl"), theirs):
            return "the size of a type is up to the target"
        third = self.of_spirv(case, ours)
        if is_same(ours, third):
            return "upstream's SPIR-V has the values of slag, and its HLSL others"
        if moved(theirs, third):
            return "upstream's HLSL and SPIR-V have different values, and slag others"
        source = self.parts(case)
        if not source:
            return None
        for changes in other_words.endings(source) if NO_RESULT in said else ():
            other = case.other("ending", mixed.replaced(source.text, changes))
            given, filled = self.run(self.slagc, other), self.run(self.slagc, other, "-zero-initialize")
            if is_same(filled, theirs) or moved(filled, given) or is_same(ours, given) and is_same(ours, self.theirs(other)):
                return "a function of the program ends without a result"
        for rule, what in SAME.items():
            changes = []
            for change in rule(source):
                is_free = all(change[1] <= start or change[0] >= end for start, end, _ in changes)
                if is_free and is_same(ours, self.run(self.slagc, case.other("one", mixed.replaced(source.text, [change])))):
                    changes.append(change)
            other = changes and case.other("same", mixed.replaced(source.text, changes))
            if other and is_same(ours, self.run(self.slagc, other)) and is_same(ours, self.theirs(other)):
                return f"upstream has the values of slag {what}"
        for rule, what in INSTEAD.items():
            other = (changes := rule(source)) and case.other("instead", mixed.replaced(source.text, changes))
            if other and is_same(theirs, self.run(self.slagc, other)) and is_same(theirs, self.theirs(other)):
                return f"upstream does not look at {what}"
        # What stands for NaN in these builds is large, and must not make the others look small.
        if not NOT_FINITE.search(case.text) and all(is_same(self.run(build, case), self.of_hlsl(build, case, hlsl), theirs) for build in self.settled):
            return "a number decides that is not finite, or right beside another one"
        # A derivative that does not exist is NaN for one and infinity for the other. Where it exists, both have to give the same.
        ends = [(answer.buffers[name][0], number(answer.buffers[name][1][i])) for name, i in places for answer in (ours, theirs)]
        is_missing = DERIVATIVES.search(case.text) and all(ty == "float" and not math.isfinite(value) for ty, value in ends)
        for rule, what in OPEN.items():
            changes = (rule is not other_words.zeros or is_missing) and rule(source)
            if not changes:
                continue
            other = case.other("open", mixed.replaced(source.text, changes))
            a, b = self.run(self.slagc, other), self.theirs(other)
            if is_same(a, b) or is_same(a, theirs) or is_same(ours, b):
                return what
        return None

    def is_elsewhere(self, case, ours, theirs):
        """Whether both have the same in every field, slag where upstream's reflection says, and upstream's code somewhere else.

        This is only asked about structs that hold a value of an interface. All other buffers have to be the same."""
        names = {name for name, _ in differing(case.text, ours, theirs) or ()}
        mine = self.elements(self.slangc, case) if names else {}
        if not names or not all(name in mine and holds_interface(mine[name]) for name in names):
            return False
        *_, hlsl = self.hlsl(self.slangc, case, "-line-directive-mode", "none")
        made = self.elements(self.slagc, hlsl)
        for name, other in zip(buffers_in(case.job), buffers_in(case.job, hlsl.text)):
            if name in names and not (other in made and are_same_fields(mine[name], made[other], ours.buffers[name][1], theirs.buffers[name][1])):
                return False
        return True

    def elements(self, compiler, case):
        """What a compiler says about the elements of the buffers of a program that hold structs."""
        about = case.path.with_suffix(".json")
        words = [compiler, case.path, *case.near, "-target", "hlsl", "-entry", case.entry(), "-stage", "compute", "-matrix-layout-row-major"]
        how, _ = mixed.ask(*words, "-o", case.path.with_suffix(".again"), "-reflection-json", about)
        types = {p["name"]: p["type"].get("resultType", {}) for p in reflection(about)} if how == "accepts" else {}
        return {name: ty for name, ty in types.items() if ty.get("kind") == "struct"}

    def of_spirv(self, case, like):
        """What upstream's SPIR-V leaves behind on the first driver of VULKAN_DRIVER that can run it, in buffers as in another answer. Without buffers if none can."""
        run, drivers = os.environ.get("VULKAN_RUN"), os.environ.get("VULKAN_DRIVER", "").split(os.pathsep)
        if not run:
            return Answer("refuses")
        module, about, plan = (case.path.with_name(f"{case.path.stem}.upstream.{ending}") for ending in ("spv", "json", "plan"))
        # The buffers have to look like those of HLSL, because the job says what is in them.
        layout = ("-matrix-layout-row-major", "-fvk-use-scalar-layout")
        words = [self.slangc, case.path, *case.near, "-target", "spirv", "-entry", case.entry(), "-stage", "compute", *layout]
        how, said = mixed.ask(*words, "-o", module, "-reflection-json", about)
        if how != "accepts":
            return Answer("refuses", said)
        places = {p["name"]: p.get("binding", {}) for p in reflection(about)}
        lines, bound = [], []
        for command, *words in map(str.split, case.job.splitlines()):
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
        for driver in drivers:
            how, said = mixed.ask(run, plan, *filter(None, [driver]), seconds=LONGEST)
            if how == "accepts":
                break
        else:
            return Answer("refuses", said)
        found = {}
        for name, data in re.findall(r"(?m)^(\S+) ([0-9a-f]+)$", said):
            if name in like.buffers:
                ty, words = like.buffers[name]
                shown = [f"{int.from_bytes(bytes.fromhex(data[i : i + 8]), 'little'):x}" for i in range(0, len(data), 8)]
                found[name] = ty, shown[: len(words)]
        return Answer(how, said, found)

    def is_right(self, source):
        if source.path not in self.jobs:
            return False
        with tempfile.TemporaryDirectory() as folder:
            path = pathlib.Path(folder) / "test.slang"
            path.write_bytes(source.text.encode("latin-1"))
            return self.judge(path, source.path, is_explained=False)[0] == "the same values"

    def compare(self, mixer, folder, number):
        """What kind of answer the programs of a number give, and a note about it."""
        last = "slag refuses all"
        for (source, text), _ in zip(mixer.programs(number), range(mixed.TRIES)):
            kind, note, _ = self.judge(mixed.kept(folder, number, source, text), source.path)
            if kind and not kind.startswith("- "):
                return number, kind, note
            last = kind[2:] if kind else last
        return number, last, ""


def jobs_of_tests(slagc, source):
    """What upstream's compute tests run with, by their files."""
    judge, jobs = slagc.resolve().with_name("slag-conformance"), {}
    said = subprocess.run([str(judge), "jobs", "--source", str(source)], capture_output=True, text=True, check=True).stdout
    for one in re.split(r"(?m)^test ", said)[1:]:
        path, job = one.split("\n", 1)
        # A test runs in several ways, mostly with the same buffers. Other things than these would need names of the program.
        if all(line.split(" ")[0] in ("slag-job", "entry", "dispatch", "buffer") for line in job.splitlines()):
            jobs.setdefault(str(source / path), job)
    return jobs


def buffers_in(job, hlsl=None):
    """The names of the buffers in a job. In HLSL, they can have a number at the end, and there is nothing for what the code does not use."""
    names = re.findall(r"(?m)^buffer (\S+)", job)
    if hlsl is None:
        return names
    found = (re.search(rf"\b{re.escape(name)}(?:_\d+)?\b", hlsl) for name in names)
    return [m and m[0] for m in found]


def renamed(job, hlsl):
    """A job for HLSL."""
    names = dict(zip(buffers_in(job), buffers_in(job, hlsl)))
    lines = (line.split(" ") for line in job.splitlines())
    return "".join(" ".join([kind, names.get(name, name), *rest]) + "\n" for kind, name, *rest in lines if kind != "buffer" or names[name])


def longer(job):
    """A job with more room behind all that is in its buffers."""
    out = []
    for line in job.splitlines():
        if line.startswith("buffer "):
            kind, name, stride, count, *rest = line.split(" ")
            more = ["0"] * (64 * max(int(stride) // 4, 1))
            line = " ".join([kind, name, stride, str(int(count) + 64), *rest, *more])
        out.append(line)
    return "\n".join(out) + "\n"


def reflection(path):
    """What a compiler says about the parameters of a program."""
    # Upstream writes this character in a way that JSON does not have.
    return json.loads(re.sub(r"(?<!\\)\\0", r"\\u0000", path.read_text()))["parameters"]


def holds_interface(ty):
    return ty["kind"] == "Interface" or ty["kind"] == "struct" and any(holds_interface(f["type"]) for f in ty["fields"])


def fields(ours, theirs, at=0, to=0):
    """The fields of a struct: the place and the size of each, then the same in the HLSL that upstream makes of it, and whether the field holds a value of an interface."""

    def place(field):
        found = [b for b in (field.get("binding"), *field.get("bindings", ())) if b and b["kind"] == "uniform"]
        return (found[0]["offset"], found[0]["size"]) if found else (0, 0)

    # The names in HLSL have a number at the end.
    made = {re.sub(r"_\d+$", "", f["name"]): f for f in theirs["fields"]}
    for field in ours["fields"]:
        other = made.get(field["name"], {"type": {}})
        (start, size), (begin, length) = place(field), place(other)
        if field["type"]["kind"] == "struct" and other["type"].get("kind") == "struct":
            yield from fields(field["type"], other["type"], at + start, to + begin)
        else:
            yield (at + start, size), (to + begin, length), field["type"]["kind"] == "Interface"


def are_same_fields(ours, theirs, *words):
    """Whether the words in a buffer of a program and those in the same buffer of upstream's HLSL mean the same. And whether the structs in it are not the same by themselves."""
    parts = list(fields(ours, theirs))
    steps = [next(s["value"] for s in ty["sizes"] if s["kind"] == "uniform") for ty in (ours, theirs)]
    data = [b"".join(int(word, 16).to_bytes(4, "little") for word in all) for all in words]
    for i in range(min(len(d) // step for d, step in zip(data, steps))):
        for *places, is_interface in parts:
            a, b = (d[i * step + at :][:size] for d, step, (at, size) in zip(data, steps, places))
            if is_interface:
                # slag says in four words which type it is, and upstream in one. If there is only one type, upstream says nothing.
                is_equal = a[16:].startswith(b) or len(b) > 4 and a[16:].startswith(b[4:])
            else:
                x, y = ([f"{int.from_bytes(d[k : k + 4], 'little'):x}" for k in range(0, len(d), 4)] for d in (a, b))
                is_equal = a == b or len(a) == len(b) and len(a) % 4 == 0 and not unlike("-", x, y, y)
            if not is_equal:
                return False
    return any(a != b for a, b, _ in parts)


def number(word):
    return struct.unpack("f", struct.pack("I", int(word, 16)))[0]


def differing(text, ours, theirs, size=None):
    """The places of the words that differ, each as a buffer and a number, as far as the program decides about them. Nothing if there are no words to compare.

    The greatest number in a buffer says how exact the others are. It is that of the second answer if no other one is given for it."""
    if ours.how != "accepts" or theirs.how != "accepts":
        return None
    interfaces = {*re.findall(r"\binterface\s+(\w+)", text), *re.findall(r"\bI[A-Z]\w*", text)}
    found, names = set(), [name for name in ours.buffers if name in theirs.buffers]
    for name in list(names):
        element = re.search(rf"Buffer\s*<\s*(?:some\s+|dyn\s+)?(\w+)\s*>\s*{re.escape(name)}\b", text)
        # The number of a type in a value of an interface is up to the compiler.
        if element and element[1] in interfaces:
            names.remove(name)
        else:
            found |= {(name, i) for i in unlike(*ours.buffers[name], theirs.buffers[name][1], (size or theirs).buffers[name][1])}
    return found if names else None


def unlike(ty, ours, theirs, size):
    """The places of words that are neither the same nor numbers that the same steps give in another order, among numbers of some size."""
    if len(ours) != len(theirs):
        return range(max(len(ours), len(theirs)))
    greatest = max((abs(x) for x in map(number, size) if abs(x) < 1e30), default=0)

    def is_near(a, b):
        x, y = number(a), number(b)
        low, high = sorted((int(a, 16), int(b, 16)))
        # Numbers with a fraction, of which a program only keeps the part before the point.
        if ty not in ("float", "-") or a == b:
            return a == b or low > 64 and high - low <= 2
        larger = max(abs(x), abs(y))
        # A small integer looks like a tiny float, for which nothing is near.
        is_float = math.isfinite(larger) and larger > 1e-30
        return x == y or math.isnan(x) and math.isnan(y) or is_float and abs(x - y) <= max(1e-3 * larger, 1e-5 * greatest)

    return [i for i, (a, b) in enumerate(zip(ours, theirs)) if not is_near(a, b)]


def main():
    parser = mixed.options(__doc__)
    args = parser.parse_args()
    if not args.slangc or "SLANG_SOURCE" not in os.environ:
        parser.error("SLANG_BIN and SLANG_SOURCE have to say where upstream's compiler and its tests are")
    lab = Lab(args, jobs_of_tests(args.slagc, pathlib.Path(os.environ["SLANG_SOURCE"])))
    mixer = mixed.Mixer(mixed.apart(args.slagc, sorted(lab.jobs)), lab.is_right)
    return mixed.work(args, lambda folder, number: lab.compare(mixer, folder, number))


if __name__ == "__main__":
    sys.exit(main())
