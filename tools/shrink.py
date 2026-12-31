#!/usr/bin/env python3
"""Takes parts out of a random program as long as a test still fails in the same way, so that somebody can read what is left.

    python3 tools/shrink.py --test <program> <function> --number <number> [--out <file>]

`<program>` is what `cargo test --no-run` has built, and `<function>` the test in it that fails with the program of this number.
Only tests with programs in the IR can be asked: those of `slag-passes` and `slag-emit` that make programs at random.
A test counts only what is defined, so what is left has a defined result too.
`tools/seeds.py` does this by itself with what has failed.
"""

import argparse
import concurrent.futures
import dataclasses
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import time

# What stands on the left of a line, and what a value may be replaced with.
RESULTS = re.compile(r"^\s*((?:%\d+(?:/\w+)?)(?:, %\d+(?:/\w+)?)*) = (.*)$")
VALUE = re.compile(r"%\d+")
WHOLE = re.compile(r"^u?int(8|16|64)?(_t)?$")


@dataclasses.dataclass(frozen=True)
class Node:
    """A line, or a construct with the lines that open its regions."""

    lines: tuple
    regions: tuple = ()

    def text(self):
        if not self.regions:
            return list(self.lines)
        parts = [[line, *(t for n in region for t in n.text())] for line, region in zip(self.lines, self.regions)]
        return [line for part in parts for line in part] + [self.lines[-1]]


def read(lines, at=0):
    """The nodes from here to the end of the region, and where that is."""
    nodes = []
    while at < len(lines) and not lines[at].strip().startswith("}"):
        if not lines[at].endswith("{"):
            nodes.append(Node((lines[at],)))
            at += 1
            continue
        opened, regions = [lines[at]], []
        while opened[-1].endswith("{"):
            region, at = read(lines, at + 1)
            regions.append(region)
            opened.append(lines[at])
        nodes.append(Node(tuple(opened), tuple(regions)))
        at += 1
    return tuple(nodes), at


def split(text):
    """The parts of a list. A comma inside of brackets divides nothing."""
    parts, depth = [""], 0
    for c in text:
        depth += (c in "(<{[") - (c in ")>}]")
        if c == "," and depth == 0:
            parts.append("")
        else:
            parts[-1] += c
    return [p.strip() for p in parts if p.strip()]


def results(node):
    """The values that a line or a construct gives, each with its type."""
    found = RESULTS.match(node.lines[0])
    if not found:
        return []
    names = [VALUE.match(n)[0] for n in found[1].split(", ")]
    return list(zip(names, split(found[2].removesuffix("{").rpartition(" : ")[2])))


def constants(ty):
    """What can stand for any value of a type."""
    if ty == "bool":
        return ["false", "true"]
    if WHOLE.match(ty):
        return [f"{ty}(0)", f"{ty}(1)"]
    if ty in ("half", "float", "double"):
        return [f"{ty}(0.0)", f"{ty}(1.0)"]
    return [f"zero<{ty}>"]


def without(nodes, new):
    """The nodes with other values in the place of some."""
    if not new:
        return nodes
    swap = lambda line: VALUE.sub(lambda v: new.get(v[0], v[0]), line)
    return tuple(Node(tuple(map(swap, n.lines)), tuple(without(r, new) for r in n.regions)) for n in nodes)


def smaller(nodes):
    """Ways to make the nodes of one region smaller, with the values that then stand for lost ones, the ways that take most first."""
    size = len(nodes)
    while size:
        for at in range(0, len(nodes), size):
            lost = [r for n in nodes[at : at + size] for r in results(n)]
            choices = [constants(ty) for _, ty in lost]
            rest = nodes[:at] + nodes[at + size :]
            yield rest, {name: c[0] for (name, _), c in zip(lost, choices)}
            if size == 1 and lost:
                yield rest, {name: c[-1] for (name, _), c in zip(lost, choices)}
                # An operand of the same type does as well. The program says itself whether the types fit.
                operands = dict.fromkeys(VALUE.findall(nodes[at].lines[0].partition(" = ")[2]))
                for v in list(operands)[:3]:
                    yield rest, {name: v for name, _ in lost}
        size //= 2
    for at, node in enumerate(nodes):
        for region in node.regions:
            # What ends the region says what the construct gives, and what opens it says how its values start.
            last = split(region[-1].lines[0].strip().partition(" ")[2]) if region and not region[-1].regions else []
            given = dict(zip((name for name, _ in results(node)), last))
            started = dict(re.findall(r"(%\d+)[^:,()]*: [^=]*? = ((?:%\d+)|(?:\w+\([^()]*\))|\w+)", node.lines[0].partition("(")[2]))
            yield nodes[:at] + without(region[:-1], started) + nodes[at + 1 :], {**given, **{k: v for k, v in started.items() if k not in given}}


def tries(nodes, is_top=True):
    """All programs that are one step smaller. Each comes as a call, because most of them are never looked at."""
    for new, values in smaller(nodes):
        yield (lambda new=new, values=values: without(new, values)), values
    for at, node in enumerate(nodes):
        for k, region in enumerate(node.regions):
            for make, values in tries(region, False):

                def made(at=at, node=node, k=k, make=make, values=values):
                    regions = node.regions[:k] + (make(),) + node.regions[k + 1 :]
                    return nodes[:at] + (Node(node.lines, regions),) + nodes[at + 1 :]

                # A value can be used behind its construct too, but no function sees the values of another one.
                yield (made if is_top else lambda made=made, values=values: without(made(), values)), values


def shrink(text, is_wrong, jobs, seconds):
    """The smallest program that is still wrong, or the best one after so many seconds."""
    program, _ = read(text.splitlines())
    end = time.monotonic() + seconds
    write = lambda nodes: "".join(f"{line}\n" for n in nodes for line in n.text())
    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        at, has_changed = 0, False
        while time.monotonic() < end:
            ways = [make for make, _ in tries(program)]
            if at >= len(ways):
                if not has_changed:
                    break
                at, has_changed = 0, False
                continue
            # Many ways lead nowhere, so all of them are tried on the same program until one is right.
            for start in range(at, len(ways), jobs):
                some = [make() for make in ways[start : start + jobs]]
                right = [new for new, wrong in zip(some, pool.map(is_wrong, map(write, some))) if wrong]
                at = start if right else start + jobs
                if right or time.monotonic() >= end:
                    break
            if right:
                program, has_changed = right[0], True
    return write(program)


class Case:
    """A test that fails with one program, and the way in which it does."""

    def __init__(self, program, function, number, env, cause):
        """`cause` says what is wrong, from all that the test says, or nothing if no program is."""
        self.words = [program, function, "--exact", "--nocapture", "--test-threads", "1"]
        self.env = {**env, "SLAG_FIRST_PROGRAM": str(number)}
        self.cause = cause
        self.count = 1
        self.wanted = None

    def said(self, more):
        env = {**self.env, "SLAG_RANDOM_PROGRAMS": str(self.count), **more}
        try:
            done = subprocess.run(self.words, env=env, capture_output=True, timeout=60)
        except subprocess.TimeoutExpired:
            return None
        said = "\n".join(s.decode(errors="replace") for s in (done.stdout, done.stderr))
        # A test names the program that is wrong. Without that it says that it has seen too little, or that the text is no program.
        return self.cause(said) if done.returncode < 0 or re.search(r"\b[Ss]eed \d+", said) else None

    def is_wrong(self, text):
        # The test leaves its files next to the program.
        with tempfile.TemporaryDirectory() as folder:
            file = pathlib.Path(folder, "program.ir")
            file.write_text(text)
            return self.wanted is not None and self.said({"SLAG_PROGRAM": str(file)}) == self.wanted

    def start(self):
        """The text of the program that fails, or nothing."""
        drivers = [d for d in self.env.get("VULKAN_DRIVER", "").split(os.pathsep) if d]
        # A test about several drivers has to run only the one that is wrong.
        for driver in drivers if len(drivers) > 1 else [None]:
            if driver:
                self.env["VULKAN_DRIVER"] = driver
            # Some tests make programs of three sizes, and with fewer than four none at all.
            for self.count in (1, 4):
                with tempfile.TemporaryDirectory() as folder:
                    self.wanted = self.said({"SLAG_PROGRAMS_TO": folder})
                    texts = sorted((p.read_text() for p in pathlib.Path(folder).iterdir()), key=len)
                found = next((t for t in texts if self.is_wrong(t)), None)
                if found:
                    return found
        return None


def main():
    import seeds

    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--test", nargs=2, required=True, metavar=("program", "function"))
    parser.add_argument("--number", type=int, required=True)
    parser.add_argument("--jobs", type=int, default=os.cpu_count())
    parser.add_argument("--seconds", type=float, default=600)
    parser.add_argument("--out", type=pathlib.Path)
    options = parser.parse_args()
    case = Case(*options.test, options.number, dict(os.environ), seeds.cause)
    text = case.start()
    if text is None:
        sys.exit("the test does not fail with this program when it is given as a text")
    small = shrink(text, case.is_wrong, options.jobs, options.seconds)
    print(f"{case.wanted}: {len(text.splitlines())} lines before, {len(small.splitlines())} after", file=sys.stderr)
    if options.out:
        options.out.write_text(small)
    else:
        print(small, end="")


if __name__ == "__main__":
    main()
