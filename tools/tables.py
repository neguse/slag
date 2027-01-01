"""Asks slag whole tables of small questions, and compares its answers with those of upstream.

    python3 tools/tables.py [--slagc <path>] [--table <name>,...] [--out <file>]
    python3 tools/tables.py --ask-upstream [--slangc <path>] [--slagc <path>] [--table <name>,...] [--out <file>]

Many rules of the language are tables: which type converts to which, which operator takes which types, which constructor makes a struct.
Programs that are made at random find one wrong place of such a table at a time, so this asks about all of them.
A question is a few declarations, and the answer is whether a compiler accepts them.
In some tables the answer is also what the declarations calculate.
There are these tables:

{tables}

`conformance/tables.tsv` keeps what upstream says, because asking it takes much longer than asking slag.
`--ask-upstream` asks it again and writes that file, which is needed for new questions and for a new version of upstream.
It uses the compiler in the folder SLANG_BIN if no other is given, and it also shows why upstream refuses what slag accepts.

Many questions share a file, and only those with different answers are asked again alone.
So a mistake that needs a file with one question can stay hidden.
What a question calculates comes from slag's interpreter, which runs the question and the HLSL that upstream makes of it.
The table `functions` takes the names from the text of upstream's library in the folder SLAG_UPSTREAM_LIBRARY, which `tools/check.py` makes.
What only one of them refuses is put together by the message and the place, because one rule answers many questions.
`--out` keeps all these questions with both answers, and `@` stands for a number in them that makes their names different.
The exit code is 1 when only slag refuses a question or calculates something else, and KNOWN does not name it, or when slag crashes, hangs or finds a mistake of its own.
"""

import argparse
import base64
import bisect
import collections
import concurrent.futures
import dataclasses
import hashlib
import json
import os
import pathlib
import re
import sys
import tempfile
import zlib

from mixed import ask
from questions import attributes, constructors, conversions, fields, fields_2026, fields_zeroed, functions, operators, sizes, starts, words, zeroed

ROOT = pathlib.Path(__file__).resolve().parent.parent
# A line for each table, with its name, a hash that says to which questions the answers belong, and the packed answers in their order.
ANSWERS = ROOT / "conformance/tables.tsv"
# Each has a `PRELUDE` that stands before the questions, and in `BATCH` how many of them go into one file.
# `questions()` gives the place that a question is about, what is at this place, and the text.
# With `NUMBERS`, a question has a function `f@()` that writes so many numbers into the buffer `numbers` from `$` on.
# `OPTIONS` are for both compilers.
TABLES = {m.__name__.split(".")[1]: m for m in (conversions, operators, functions, words, attributes, constructors, fields, fields_zeroed, fields_2026, sizes, starts, zeroed)}
# What only slag refuses on purpose: a pattern for the table, the place and what is there, and the reason.
# docs/scope.md leaves out programs for the host, and docs/conformance.md has a row for each of the others that a program can contain.
KNOWN = {
    r"^(conversions|operators): .*\bNativeString\b": "only programs for the host have the type `NativeString`",
    r'^conversions: .* \| (String|(String|"text") \| void\*)$|^attributes: .* \| RootSignature\(\{ 1 \}\)$': "only programs for the host make a `String` of another value, or take its address",
    r"^conversions: ((assign|return) \| \{.*\}|same type \| (float|int)\[\]) \| (float|int)\[\]$": "upstream makes wrong code of an array without a length",
    r"^operators: ~a \| 1\.5[hl]?$": "upstream changes the sign of a written number, and refuses `~` for a variable",
    r"^functions: (copysign_(half|float|double)|_WaveCountBits) \|": "these functions are parts of others in upstream's library, and no known program calls them",
    r"^(words|attributes): .* \| \[?ValueTypeOnly\b": "the release of upstream does not know this attribute, and the pinned source refuses it as well",
    r"^words: global constant buffer \| __global$": "upstream writes code that no validator accepts",
    r"^words: value parameter \| [us]norm$": "upstream refuses every use of such a parameter",
    r"^attributes: .* \| PrimalSubstitute\((int|S1)\)$": "upstream overlooks an attribute that names a type in the place of a function",
}
FILE = "questions.slang"
# This stands before the questions of a table with numbers, and this calls them.
BUFFER = "RWStructuredBuffer<int> numbers;\n"
MAIN = '[shader("compute")] [numthreads(1, 1, 1)] void main()'
# What the interpreter shows for a number that nothing has set. The second one has been a `float`.
UNSET = (-0x32323233, -0x19B9B9A0)
# A parser that has not understood a question goes on somewhere behind it. This stands there, so that the next question is not blamed.
END = "struct End@ { int a; };"
ERROR = re.compile(rf"(?m)^(fatal |internal )?error(?:\[(\w+)\])?: ([^\n]*)(?:\n +--> [^\n]*?{re.escape(FILE)}:(\d+):)?")


@dataclasses.dataclass(frozen=True)
class Refusal:
    number: str
    words: str
    # The compiler has not judged the question, but has ended by a mistake of its own or not at all.
    is_broken: bool = False


@dataclasses.dataclass(frozen=True)
class Row:
    place: str
    what: str
    text: str
    # Why a compiler refuses the question, or else its numbers. `None` stands for a number that upstream leaves open.
    slag: "Refusal | tuple"
    upstream: "Refusal | tuple"

    def kind(self):
        refusals = [isinstance(answer, Refusal) for answer in (self.slag, self.upstream)]
        if refusals[0] and self.slag.is_broken:
            return "slag breaks"
        if refusals[1] and self.upstream.is_broken:
            return "upstream breaks"
        if any(refusals):
            return "both refuse" if all(refusals) else "only slag refuses" if refusals[0] else "only upstream refuses"
        return "both accept" if all(b in (None, a) for a, b in zip(self.slag, self.upstream)) else "other numbers"


KINDS = ["both accept", "both refuse", "only upstream refuses", "only slag refuses", "other numbers", "upstream breaks", "slag breaks"]


# What the file keeps of upstream's reasons.
REFUSED = Refusal("", "refuses")


def refusal(inside, number, message):
    # Upstream reports an exception of its own as an error with the number E99997.
    return Refusal(number or "", message, inside == "internal " or number == "E99997")


def run(slagc, path, buffer, count, *options):
    """How slag ends when it runs a program, what it says, and the numbers in a buffer after that."""
    plan = path.with_suffix(".txt")
    plan.write_text(f"slag-job 1\nentry main\ndispatch 1 1 1\nbuffer {buffer} 4 {count} - - out{' 0' * count}\n")
    how, said = ask(slagc, path, "-entry", "main", "-stage", "compute", *options, "-run", plan)
    found = re.search(r"(?m)^output .*", said)
    words = found[0].split()[3:] if found else []
    return how, said, [(int(word, 16) ^ 1 << 31) - (1 << 31) for word in words]


def ask_slag(args, path, count, options):
    """How slag ends, what it says, and the numbers that the questions write if they have any."""
    return run(args.slagc, path, "numbers", count, *options) if count else (*ask(args.slagc, path, "-no-codegen", *options), [])


def ask_upstream(args, path, count, options):
    if not count:
        return *ask(args.slangc, path, "-no-codegen", *options), []
    hlsl = path.with_suffix(".hlsl")
    code = ("-target", "hlsl", "-entry", "main", "-stage", "compute", "-line-directive-mode", "none", "-o", hlsl)
    how, said = ask(args.slangc, path, *options, *code)
    if how != "accepts":
        return how, said, []
    how, said, numbers = run(args.slagc, hlsl, "numbers_0", count)
    return how if how == "accepts" else UNREADABLE, said, [None if n in UNSET else n for n in numbers]


# Upstream accepts the questions, but slag cannot run the code for them.
UNREADABLE = "writes code that cannot run"


def answers_of(compiler, args, table, texts, folder, asked=None):
    """What a compiler answers to some of the questions, by their places in the list. All that it accepts are in one file."""
    left, found = list(range(len(texts))) if asked is None else asked, {}
    each = getattr(table, "NUMBERS", 0)
    while left:
        file, starts = table.PRELUDE, []
        if each:
            file += BUFFER
        for place, i in enumerate(left):
            starts.append(file.count("\n") + 1)
            text = texts[i].replace("$", str(each * place)) if each else texts[i]
            file += f"{text}\n{END}\n".replace("@", f"_{i}")
        if each:
            file += f"{MAIN} {{ {' '.join(f'f_{i}();' for i in left)} }}\n"
        (folder / FILE).write_text(file)
        how, said, numbers = compiler(args, folder / FILE, each * len(left), getattr(table, "OPTIONS", ()))
        if how == "accepts":
            return {**found, **{i: tuple(numbers[each * place :][:each]) for place, i in enumerate(left)}}
        new = {}
        for inside, number, message, line in ERROR.findall(said) if how == "refuses" else ():
            if line and starts[0] <= int(line):
                i = left[bisect.bisect_right(starts, int(line)) - 1]
                new.setdefault(i, refusal(inside, number, message))
        if not new and len(left) == 1:
            first = ERROR.search(said) if how == "refuses" else None
            # The rest of what it says is different in every run.
            end = re.search(r"panicked at [^\n]*\n[^\n]*|error\[S0002\][^\n]*", said)
            unknown = Refusal("", " ".join([f"{how}:", *end[0].split()]) if end else how, how != "refuses")
            new[left[0]] = (None,) * each if how == UNREADABLE else refusal(*first.groups()[:3]) if first else unknown
        elif not new:
            # Nothing says which question it is, so smaller files have to.
            middle = len(left) // 2
            for part in left[:middle], left[middle:]:
                new.update(answers_of(compiler, args, table, texts, folder, part))
            if how not in ("refuses", "does not end", UNREADABLE) and not any(isinstance(a, Refusal) and a.is_broken for a in new.values()):
                new[left[0]] = Refusal("", f"{how}, but only together with the questions behind it", True)
            return {**found, **new}
        found.update(new)
        left = [i for i in left if i not in new]
    return found


def hash_of(table, questions):
    """What the answers of upstream depend on."""
    pinned = (ROOT / "conformance/pinned.tsv").read_text(encoding="utf-8")
    release = re.search(r"(?m)^release\t.*", pinned)[0]
    asked = [release, table.PRELUDE, questions, *getattr(table, "OPTIONS", ())]
    return hashlib.sha256(json.dumps(asked).encode()).hexdigest()


def kept_answers():
    """The lines of the file with upstream's answers, by the names of the tables."""
    lines = ANSWERS.read_text(encoding="ascii").splitlines() if ANSWERS.exists() else []
    return {line.split("\t")[0]: line for line in lines}


def upstream_answers(name, table, questions):
    """What upstream has answered to each question, or nothing if it has been asked others."""
    line = kept_answers().get(name)
    if not line or line.split("\t")[1] != hash_of(table, questions):
        return None
    kept = zlib.decompress(base64.b85decode(line.split("\t")[2])).decode()
    if not hasattr(table, "NUMBERS"):
        return [() if answer == "1" else REFUSED for answer in kept]
    return [tuple(None if n == "?" else int(n) for n in answer.split(" ")) if answer else REFUSED for answer in kept.split(",")]


def keep_answers(name, table, rows):
    answers = [None if isinstance(row.upstream, Refusal) else row.upstream for row in rows]
    if hasattr(table, "NUMBERS"):
        text = ",".join(" ".join("?" if n is None else str(n) for n in answer or ()) for answer in answers)
    else:
        text = "".join("0" if answer is None else "1" for answer in answers)
    packed = base64.b85encode(zlib.compress(text.encode(), 9)).decode()
    lines = kept_answers()
    lines[name] = "\t".join([name, hash_of(table, [(row.place, row.what, row.text) for row in rows]), packed])
    ANSWERS.write_text("".join(f"{lines[name]}\n" for name in TABLES if name in lines), encoding="ascii")


def compare(args, table, questions, kept):
    """What both compilers answer to each question. Upstream is asked if nobody has kept its answers."""

    def rows_from(start):
        part = questions[start : start + table.BATCH]
        with tempfile.TemporaryDirectory() as temporary:
            folder, texts = pathlib.Path(temporary), [text for *_, text in part]

            def ask_all(compiler):
                return answers_of(compiler, args, table, texts, folder)

            def ask_alone(compiler, i):
                return answers_of(compiler, args, table, [texts[i]], folder)[0]

            def row(i):
                return Row(*part[i], ours[i], theirs[i])

            ours = ask_all(ask_slag)
            if kept:
                theirs = kept[start : start + table.BATCH]
                # Another question can be the reason why slag answers something else to this one.
                for i in range(len(part)):
                    if row(i).kind() in ("only slag refuses", "other numbers"):
                        ours[i] = ask_alone(ask_slag, i)
                return [row(i) for i in range(len(part))]
            theirs = ask_all(ask_upstream)
            seen_syntax = False
            for i in range(len(part)):
                kind = row(i).kind()
                is_syntax = kind == "both refuse" and any(r[i].number.startswith("E2") for r in (ours, theirs))
                # Another question can be the reason for a difference, so this one is asked again alone.
                # A parser that does not know a word can take the next one for a new name, and then no other question may use it.
                if kind in ("only slag refuses", "only upstream refuses", "other numbers") or is_syntax and seen_syntax:
                    ours[i], theirs[i] = ask_alone(ask_slag, i), ask_alone(ask_upstream, i)
                seen_syntax |= is_syntax
            return [row(i) for i in range(len(part))]

    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        return [row for rows in pool.map(rows_from, range(0, len(questions), table.BATCH)) for row in rows]


def rules(rows, compiler):
    """The rows by what this compiler says, without what is different in every question, and by the place. The largest group comes first."""
    groups = collections.defaultdict(list)
    for row in rows:
        why = getattr(row, compiler)
        message = re.sub(r"\b\d+\b", "N", re.sub(r"'[^']*'|\([^)]*\)", "'…'", why.words))
        groups[row.place, f"{why.number}: {message}" if why.number else message].append(row)
    return sorted(groups.items(), key=lambda g: -len(g[1]))


def numbers(answer):
    return " ".join("?" if n is None else str(n) for n in answer)


def report(name, rows, is_kept):
    """Shows how often there was each answer, and the rules behind the differences. Gives whether slag is wrong.

    Nobody has kept upstream's reasons, so they are shown only when it has been asked."""
    by_kind = {kind: [row for row in rows if row.kind() == kind] for kind in KINDS}
    print(f"{name}: {len(rows)} questions")
    for kind, some in by_kind.items():
        print(f"{len(some):8} {kind}")
    known, new = collections.Counter(), {"only slag refuses": [], "other numbers": []}
    for kind in new:
        for row in by_kind[kind]:
            reason = next((why for pattern, why in KNOWN.items() if re.search(pattern, f"{name}: {row.place} | {row.what}")), None)
            if reason:
                known[kind, reason] += 1
            else:
                new[kind].append(row)
    for kind, some, compiler in (
        ("only upstream refuses", by_kind["only upstream refuses"], "upstream"),
        ("upstream breaks", by_kind["upstream breaks"], "upstream"),
        ("only slag refuses", new["only slag refuses"], "slag"),
        ("slag breaks", by_kind["slag breaks"], "slag"),
    ):
        groups = [] if is_kept and compiler == "upstream" else rules(some, compiler)
        if groups:
            print(f"  {kind}, by {len(groups)} rules:")
        for (place, message), found in groups:
            examples = [row.what for row in found[:: -(-len(found) // 3)]]
            print(f"{len(found):8} {place}: {message}, as in {'; '.join(examples)}")
    by_place = collections.defaultdict(list)
    for row in new["other numbers"]:
        by_place[row.place].append(row)
    for place, found in by_place.items():
        print(f"{len(found):8} other numbers in {place}, as in")
        for row in found[:: -(-len(found) // 3)]:
            print(f"{'':12}{row.what}: {numbers(row.slag)}, and upstream {numbers(row.upstream)}")
    accepted = {row.place for row in rows if row.kind() != "both refuse"}
    silent = [place for place in dict.fromkeys(row.place for row in rows) if place not in accepted]
    if silent:
        print(f"{len(silent):8} places say nothing, because both refuse all questions there: {', '.join(silent)}")
    for (kind, reason), count in known.items():
        print(f"{count:8} {kind}, and this is known: {reason}")
    return bool(any(new.values()) or by_kind["slag breaks"])


def main():
    tables = "\n".join(f"    {name:12} {module.__doc__.splitlines()[0]}" for name, module in TABLES.items())
    parser = argparse.ArgumentParser(description=__doc__.format(tables=tables), formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--slagc", default=ROOT / "target/release/slagc")
    parser.add_argument("--ask-upstream", action="store_true", help="ask upstream as well, and keep its answers")
    parser.add_argument("--slangc", default=os.environ.get("SLANG_BIN") and pathlib.Path(os.environ["SLANG_BIN"]) / "slangc")
    parser.add_argument("--table", default=",".join(TABLES), help="only these")
    parser.add_argument("--jobs", type=int, default=os.cpu_count())
    parser.add_argument("--out", type=pathlib.Path, help="where to write the questions with different answers")
    args = parser.parse_args()
    names = args.table.split(",")
    unknown = [name for name in names if name not in TABLES]
    if unknown:
        parser.error(f"there is no table '{unknown[0]}'")
    if args.ask_upstream and not args.slangc:
        parser.error("neither --slangc nor SLANG_BIN says where upstream's compiler is")
    if "functions" in names and "SLAG_UPSTREAM_LIBRARY" not in os.environ:
        parser.error("SLAG_UPSTREAM_LIBRARY has to say where the text of upstream's library is, or --table has to leave out 'functions'")
    is_wrong, kept = False, {}
    for name in names:
        table = TABLES[name]
        questions = list(table.questions())
        answers = None if args.ask_upstream else upstream_answers(name, table, questions)
        if not answers and not args.ask_upstream:
            sys.exit(f"{ANSWERS.relative_to(ROOT)} has no answers to these questions of '{name}', so `--ask-upstream` has to ask for them")
        rows = compare(args, table, questions, answers)
        if args.ask_upstream:
            keep_answers(name, table, rows)
        is_wrong |= report(name, rows, bool(answers))
        sys.stdout.flush()
        different = [row for row in rows if row.kind() not in ("both accept", "both refuse")]
        kept[name] = {"prelude": table.PRELUDE, "questions": len(rows), "differences": [dataclasses.asdict(row) for row in different]}
    if args.out:
        args.out.write_text(json.dumps(kept, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    sys.exit(is_wrong)


if __name__ == "__main__":
    main()
