#!/usr/bin/env python3
"""Runs the tests that make programs at random with numbers that nobody has tried, and puts together what fails in the same way.

    python3 tools/seeds.py --first <number> [--times <n>] [--part <number>] [--out <file>] [<test> ...]
    python3 tools/seeds.py --table <file> ...

`cargo test` and `tools/check.py` take the same programs every time, so that they always say the same about a commit.
They find nothing in other programs, so this tool asks for those.
Without names it takes all tests:

{tests}

`--first` is the number of the first program, and `--times` says how many times as many programs as usual there are.
Machines that share the work get the same two and a `--part` each, from 0 on. No program is in two parts.
Most tests stop at the first program that fails, so they go on behind it until all programs have had their turn.
`--out` writes what each call has found as soon as it ends, and `--table` puts such files together.
What comes from outside is what `tools/check.py --fetch-only` has got. A test that lacks something is left out.

Known mistakes of other tools are no news, and programs of parts of real ones always have some failures.
The exit code is 1 when there is more than that, and the programs are shown. With `--out` it only says whether the tests could run, because a part is too small to tell.
"""

import argparse
import collections
import concurrent.futures
import dataclasses
import json
import math
import os
import pathlib
import re
import shutil
import subprocess
import sys
import time

import check
import mixed_values


@dataclasses.dataclass(frozen=True)
class Test:
    what: str
    # How many programs one call takes. With much fewer, some tests say that their programs show too little.
    usual: int
    # The package and a pattern for the names of the functions, for tests in Rust. The others are tools of the same name.
    package: str = ""
    functions: str = ""
    # What it cannot run without, and what it checks less without.
    needs: tuple = ()
    uses: tuple = ()
    # How many of a thousand programs fail on any day: what slag refuses although nobody needs it.
    rate: float = 0
    # For how many of a thousand programs the tool itself finds the reason why slag and upstream differ.
    explained: float = 0


TESTS = {
    "inference": Test("which types generic parameters become, against upstream", 300, needs=("SLANG_BIN",)),
    "values": Test("what a value starts with that a program does not write, against upstream", 400, needs=("SLANG_BIN",), uses=("SLAG_DXC",)),
    "gradients": Test("derivatives, against mathematics", 2000, uses=("SLANG_BIN",)),
    "places": Test(
        "where the fields of structs lie, by the compilers of the platforms",
        100,
        uses=("SLAG_SPIRV_VAL", "SLAG_CHECK_GLSL", "SLAG_CHECK_WGSL", "SLAG_DXC", "METAL_RUN", "SLANG_BIN"),
    ),
    "mixed": Test(
        "whether slag accepts programs of parts of real ones, against upstream",
        2000,
        needs=("SLANG_BIN", "SLANG_SOURCE"),
        uses=("SLAG_SPIRV_VAL", "SLAG_DXC"),
        rate=1.3,
    ),
    "mixed_values": Test(
        "what programs of parts of upstream's tests compute, against upstream",
        400,
        needs=("SLANG_BIN", "SLANG_SOURCE"),
        uses=("VULKAN_RUN", "VULKAN_DRIVER"),
        explained=2.9,
    ),
    "sources": Test("damaged sources", 3000, "slag-syntax", "random_mistakes"),
    "damaged": Test("damaged texts of the IR", 4000, "slag", "a_damaged_text"),
    "derivatives": Test("derivatives in both directions, against differences", 60, "slag", "derivatives_agree_with"),
    "threads": Test("threads that run together, against each of them alone", 300, "slag-interp", "parted_threads"),
    "passes": Test("what a program computes after a pass", 400, "slag-passes", "random_programs|random_loops|of_random"),
    "whole": Test("what a shader computes after all passes, for every target", 400, "slag-passes", "random_shaders"),
    "dxil": Test("what a shader computes in DXIL", 400, "slag-emit", "dxil_random", uses=("SLAG_DXC",)),
    "gpu": Test(
        "what a shader computes on a GPU or a driver",
        400,
        "slag-emit",
        "gpu_random",
        uses=("METAL_RUN", "VULKAN_RUN", "SLAG_SPIRV_VAL", *check.DRIVERS),
    ),
}
# Causes that are mistakes of other tools. They come back with other numbers, so they stand apart in the table.
# Only what a test cannot tell by itself belongs here, because nobody looks at these programs any more.
KNOWN = {
    r"Internal compiler error": "Apple's compiler ends with a mistake of its own",
    # `crates/slag-emit/tests/compare/other_form.rs` says when this is so. The table names the form, so that somebody can check it.
    r"(\S+) is only right without (.+)": r"\1 is only right with the same code without \2",
}
# How a test says that a driver is to blame for a program.
THEIRS = re.compile(r"^seed (\d+): (\S+ is only right without .+)\n", re.M)
# Causes that are always news, also in a test that has a rate: slag ends by itself or never, or a tool has not done its work.
NEVER = re.compile(r"slag (breaks off|finds a mistake|does not end:)|the tool ends")
# No program of these tests keeps the machine busy for so long.
LONGEST = 1200
# How many programs of a test are shown, and how much of each. GitHub takes no more than a mebibyte.
SHOWN, LETTERS = 10, 5000
SEED = re.compile(r"\b[Ss]eed (\d+)")
# The line of a panic, and the functions that led to it. Everybody uses the tables of `slag-base`, so its functions say nothing.
PANIC = re.compile(r"panicked at ([^\n]*?):\d+:\d+:\n([^\n]*)")
CALLER = re.compile(r"^ +\d+: (?:<)?(slag(?!_base)\w*::[^\n]+)", re.M)


@dataclasses.dataclass
class Failure:
    test: str
    number: int
    cause: str
    said: str


def cause(said):
    """What failures of the same kind have in common."""
    panic = PANIC.search(said)
    if panic and "/tests/" not in panic[1].replace("\\", "/"):
        caller = CALLER.search(said)
        where = re.sub(r"::h[0-9a-f]{16}$", "", caller[1]) if caller else panic[1]
        return f"panic in {where}: {plain(panic[2])}"
    # A test names the program first. What is wrong with it follows on the same line or on the next ones, and then the program itself.
    start = SEED.search(said)
    rest = said[start.end() :] if start else said
    words = [line.strip(' :,|[]"') for line in re.split(r"\n| \| ", rest)]
    return plain(next((w for w in words if len(w) > 9), "it says nothing"))


def known(cause):
    """Which mistake of another tool this is."""
    found = ((re.search(pattern, cause), why) for pattern, why in KNOWN.items())
    return next((m.expand(why) for m, why in found if m), None)


def plain(text):
    """A message without what is different in every program, and without the folders of files."""
    text = re.sub(r"(?:/[^\s/:]+)+/", "", text)
    text = re.sub(r"0x[0-9a-f]+|(?<![A-Za-z])-?\d+(\.\d+)?(e-?\d+)?", "N", text)
    return re.sub(r"[%$]?\b[a-z]{1,2}N\b", "X", text)[:200]


def of_rust(name, program, function, numbers, env):
    """What fails in a test of Rust with these programs."""
    at, failures = numbers.start, []
    while at < numbers.stop:
        given = {"SLAG_FIRST_PROGRAM": str(at), "SLAG_RANDOM_PROGRAMS": str(numbers.stop - at), "RUST_BACKTRACE": "1"}
        words = [program, function, "--exact", "--nocapture", "--test-threads", "1"]
        try:
            done = subprocess.run(words, env={**env, **given}, capture_output=True, timeout=LONGEST)
            said = "\n".join(s.decode(errors="replace") for s in (done.stdout, done.stderr))
            code = done.returncode
        except subprocess.TimeoutExpired:
            said, code = "it does not come to an end", None
        theirs = [Failure(name, int(n), why, why) for n, why in THEIRS.findall(said)]
        said = THEIRS.sub("", said)
        # The test of damaged texts goes on by itself, and only tells about mistakes that slag has found in itself.
        for number, why in re.findall(r"(\d+)\.mono-ir: (.*)", said):
            failures.append(Failure(name, int(number), plain(why), said[:20000] if why == "a panic" else why))
        if code == 0 or (failures and name == "damaged"):
            failures += theirs
            break
        seeds = sorted({int(n) for n in SEED.findall(said) if at <= int(n) < numbers.stop})
        if seeds:
            # A test that goes on by itself names all of them, each with the start of what is wrong.
            whole = re.findall(r"^seed (\d+): (.*)", said, re.M) if len(seeds) > 1 else []
            each = {int(n): why for n, why in whole} or {seeds[0]: said}
            failures += [Failure(name, n, cause(f"seed {n}: {why}" if whole else why), why[:20000]) for n, why in each.items()]
            at = max(each) + 1
            failures += [f for f in theirs if f.number < at]
        elif PANIC.search(said):
            # The test says that its programs show too little. That is no mistake of slag, and other calls have other programs.
            break
        elif numbers.stop - at == 1:
            failures.append(Failure(name, at, f"it ends with the code {code}: {plain(said[-200:])}", said[-20000:]))
            break
        else:
            # Something has ended the whole process, or it does not end. A smaller part shows which program it was.
            middle = (at + numbers.stop) // 2
            for part in range(at, middle), range(middle, numbers.stop):
                failures += of_rust(name, program, function, part, env)
            break
    return failures


def of_python(name, slagc, numbers, env):
    """What fails in one of the tools with these programs, and how often the tool says what about the others."""
    words = [sys.executable, str(check.TOOLS / f"{name}.py"), "--slagc", slagc]
    words += ["--first", str(numbers.start), "--programs", str(len(numbers))]
    done = subprocess.run(words, env=env, capture_output=True, text=True, errors="replace")
    said = done.stdout + done.stderr
    found = re.findall(r"(?m)^error: program (\d+): (.*(?:\n    .*)*)", said)
    counts = {what: int(n) for n, what in re.findall(r"(?m)^ {,5}(\d+) (\S.*)$", said)}
    if not found and done.returncode != 0:
        why = f"the tool ends with the code {done.returncode}: {plain(said[-200:])}"
        return [Failure(name, numbers.start, why, said[-20000:])], counts
    return [Failure(name, int(n), plain(why.split("\n")[0]), why) for n, why in found], counts


def built(names, env):
    """Builds what the tests need. Gives the programs with tests of each package, and the compiler.

    These are builds for development, in which every pass checks what it leaves and numbers cannot overflow.
    """
    packages = sorted({TESTS[n].package for n in names} - {""})
    calls = [["test", "--no-run", *(w for p in packages for w in ("-p", p))]] if packages else []
    if "mixed" in names or "mixed_values" in names:
        calls += [["build", "-p", "slag-syntax", "--example", "parts"], ["build", "-p", "slag-conformance"]]
    if any(not TESTS[n].package for n in names):
        calls.append(["build", "-p", "slag-cli"])
    programs, slagc = collections.defaultdict(list), None

    def build(words, env):
        done = subprocess.run(["cargo", *words, "--message-format", "json"], cwd=check.ROOT, env=env, stdout=subprocess.PIPE, text=True)
        if done.returncode != 0:
            sys.exit("the tests cannot be built")
        return [m for m in map(json.loads, done.stdout.splitlines()) if m.get("executable")]

    if "mixed_values" in names:
        # The next build takes the place of this one, so it gets another name.
        for name, (variable, value) in mixed_values.BUILDS.items():
            (other,) = build(["build", "-p", "slag-cli"], {**env, variable: value})
            other = pathlib.Path(other["executable"])
            shutil.copy2(other, other.with_name(f"slagc-{name}{other.suffix}"))
    for message in (m for words in calls for m in build(words, env)):
        if message["profile"]["test"]:
            programs[pathlib.Path(message["manifest_path"]).parent.name].append(message["executable"])
        elif message["target"]["name"] == "slagc":
            slagc = message["executable"]
    return programs, slagc


def run(options):
    names = options.tests or list(TESTS)
    target = json.loads(subprocess.check_output(["cargo", "metadata", "--no-deps", "--format-version", "1"], cwd=check.ROOT))
    out = pathlib.Path(target["target_directory"]) / "upstream"
    parts = dict.fromkeys(p for n in names for p in (*TESTS[n].needs, *TESTS[n].uses))
    found = {p: place for p in parts if (place := check.find(p, out))}
    left_out = [n for n in names if any(p not in found for p in TESTS[n].needs)]
    names = [n for n in names if n not in left_out]
    env = check.environment(found)
    programs, slagc = built(names, env)
    # The programs that a call takes, so that no call depends on another one.
    calls = []
    for name in names:
        test = TESTS[name]
        begin = options.first + options.part * options.times * test.usual
        ranges = [range(n, n + test.usual) for n in range(begin, begin + options.times * test.usual, test.usual)]
        if not test.package:
            calls += [(name, "", of_python, (name, slagc, r, env)) for r in ranges]
            continue
        functions = [
            (p, line.split(": ")[0])
            for p in programs[test.package]
            for line in subprocess.run([p, "--list"], capture_output=True, text=True).stdout.splitlines()
            if line.endswith(": test") and re.search(test.functions, line)
        ]
        if not functions:
            sys.exit(f"no function of {test.package} has a name like '{test.functions}'")
        calls += [(name, f, of_rust, (name, p, f, r, {**env, "CARGO_TARGET_TMPDIR": ""})) for r in ranges for p, f in functions]
    rows = []
    if options.out:
        options.out.write_text("")

    def work(call):
        name, function, how, words = call
        start = time.monotonic()
        failures, counts = how(*words) if how is of_python else (how(*words), {})
        return {
            "test": name,
            "function": function,
            "programs": len(words[-2]),
            "seconds": round(time.monotonic() - start, 1),
            "failures": [dataclasses.asdict(f) for f in failures],
            "counts": counts,
        }

    # The tools and some tests use all processors by themselves, but wait for other programs most of the time.
    with concurrent.futures.ThreadPoolExecutor(options.jobs) as pool:
        for done in concurrent.futures.as_completed([pool.submit(work, c) for c in calls]):
            row = done.result()
            rows.append(row)
            for f in row["failures"]:
                print(f"{f['test']} {row['function']} {f['number']}: {f['cause']}", flush=True)
            # Something may end this process before all calls have ended.
            if options.out:
                with options.out.open("a") as out:
                    out.write(json.dumps(row) + "\n")
    return rows, left_out


def news(rows):
    """What somebody has to look at: the failures of each test that are not among its usual ones, and a line for each count that is greater than usual."""
    programs, explained, failures = collections.Counter(), collections.Counter(), collections.defaultdict(list)
    for row in rows:
        programs[row["test"]] += row["programs"]
        explained[row["test"]] += sum(n for what, n in row["counts"].items() if what.startswith("explained"))
        failures[row["test"]] += [f for f in row["failures"] if not known(f["cause"])]
    found, lines = {}, []
    for name, failed in failures.items():
        test = TESTS[name]
        found[name] = [f for f in failed if NEVER.match(f["cause"])] if test.rate else failed
        for count, rate, what in (len(failed), test.rate, "fail"), (explained[name], test.explained, "differ for a known reason"):
            usual = rate * programs[name] / 1000
            # Chance alone hardly ever gives more than this.
            most = int(usual + 3 * math.sqrt(usual))
            if count > most:
                lines.append(f"{name}: {count} of {programs[name]} programs {what}, and up to {most} are no news")
                found[name] = failed if what == "fail" else found[name]
    return found, lines


def table(rows):
    """What has run and what has failed, in Markdown."""
    counts, times = collections.Counter(), collections.Counter()
    causes = collections.defaultdict(list)
    others = collections.defaultdict(list)
    for row in rows:
        counts[row["test"]] += row["programs"]
        times[row["test"]] += row["seconds"]
        for f in row["failures"]:
            why = known(f["cause"])
            (others if why else causes)[f["test"], why or f["cause"]].append((f["number"], row["function"]))
    lines = ["| Test | Programs | Failures | Causes | Seconds |", "|---|---|---|---|---|"]
    for name in [n for n in TESTS if n in counts]:
        of_test = [found for (test, _), found in causes.items() if test == name]
        lines.append(f"| {name} | {counts[name]} | {sum(map(len, of_test))} | {len(of_test)} | {times[name]:.0f} |")
    lines += ["", f"Programs that fail for no known reason, so that somebody has to look at them: {sum(map(len, news(rows)[0].values()))}"]
    for some, head in (causes, "Cause"), (others, "Known mistake of another tool"):
        if some:
            lines += ["", f"| Test | Failures | {head} | The first programs |", "|---|---|---|---|"]
        for (name, why), found in sorted(some.items(), key=lambda c: -len(c[1])):
            first = ", ".join(f"{f} {n}".strip() for n, f in sorted(found)[:3])
            lines.append(f"| {name} | {len(found)} | {why.replace('|', '/')} | {first} |")
    answers = collections.Counter()
    for row in rows:
        answers.update({(row["test"], what): n for what, n in row["counts"].items()})
    if answers:
        lines += ["", "| Test | Programs | Answer |", "|---|---|---|"]
    order = list(TESTS)
    for (name, what), n in sorted(answers.items(), key=lambda a: (order.index(a[0][0]), -a[1])):
        lines.append(f"| {name} | {n} | {what.replace('|', '/')} |")
    return "\n".join(lines)


def main():
    about = __doc__.format(tests="\n".join(f"    {n:12} {t.what}" for n, t in TESTS.items()))
    parser = argparse.ArgumentParser(description=about, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--first", type=int, help="the number of the first program")
    parser.add_argument("--times", type=int, default=1, help="how many times the usual number of programs")
    parser.add_argument("--part", type=int, default=0, help="which part of the work this machine does")
    parser.add_argument("--jobs", type=int, default=os.cpu_count(), help="how many calls at the same time")
    parser.add_argument("--out", type=pathlib.Path, help="where to write what has failed")
    parser.add_argument("--table", type=pathlib.Path, nargs="+", metavar="file", help="put these files together, and run nothing")
    parser.add_argument("tests", nargs="*", metavar="test", help="only these")
    options = parser.parse_args()
    unknown = [name for name in options.tests if name not in TESTS]
    if unknown:
        parser.error(f"there is no test '{unknown[0]}'")
    left_out = []
    if options.table:
        rows = [json.loads(line) for file in options.table for line in file.read_text().splitlines()]
    elif options.first is None:
        parser.error("'--first' has to say which programs are new")
    else:
        check.check_rust()
        rows, left_out = run(options)
    print(table(rows))
    for name in left_out:
        print(f"\nNobody has run {name}, because this machine lacks {', '.join(TESTS[name].needs)}.")
    if not options.out:
        found, lines = news(rows)
        shown = [f for failed in found.values() for f in failed[:SHOWN]]
        lines += [f"{f['test']} {f['number']}: {f['cause']}" for f in shown]
        print("\nSomebody has to look at this:\n" if lines else "\nNothing of this is news.", *(f"- {line}" for line in lines), sep="\n")
        for f in shown:
            print(f"\n`{f['test']}` {f['number']}:\n\n~~~~~~text", f["said"][:LETTERS].rstrip(), "~~~~~~", sep="\n")
        sys.exit(bool(lines))


if __name__ == "__main__":
    main()
