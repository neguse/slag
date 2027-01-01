"""Asks slag whole tables of small questions, and compares what it accepts with what upstream accepts.

    python3 tools/tables.py [--slagc <path>] [--table <name>,...] [--out <file>]
    python3 tools/tables.py --ask-upstream [--slangc <path>] [--slagc <path>] [--table <name>,...] [--out <file>]

Many rules of the language are tables: which type converts to which, which operator takes which types.
Programs that are made at random find one wrong place of such a table at a time, so this asks about all of them.
A question is a few declarations, and the answer is whether a compiler accepts them.
There are these tables:

{tables}

`conformance/tables.tsv` keeps what upstream says, because asking it takes much longer than asking slag.
`--ask-upstream` asks it again and writes that file, which is needed for new questions and for a new version of upstream.
It uses the compiler in the folder SLANG_BIN if no other is given, and it also shows why upstream refuses what slag accepts.

Many questions share a file, and only those with different answers are asked again alone.
So a mistake that needs a file with one question can stay hidden.
The table `functions` takes the names from the text of upstream's library in the folder SLAG_UPSTREAM_LIBRARY, which `tools/check.py` makes.
What only one of them refuses is put together by the message and the place, because one rule answers many questions.
`--out` keeps all these questions with both answers, and `@` stands for a number in them that makes their names different.
The exit code is 1 when only slag refuses a question that KNOWN does not name, or when slag crashes, hangs or finds a mistake of its own.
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
from questions import attributes, conversions, functions, operators, words

ROOT = pathlib.Path(__file__).resolve().parent.parent
# A line for each table, with its name, a hash that says to which questions the answers belong, and the packed answers in their order.
ANSWERS = ROOT / "conformance/tables.tsv"
# Each has a `PRELUDE` that stands before the questions, and in `BATCH` how many of them go into one file.
# `questions()` gives the place that a question is about, what is at this place, and the text.
TABLES = {m.__name__.split(".")[1]: m for m in (conversions, operators, functions, words, attributes)}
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
    # Nothing if the compiler accepts it.
    slag: Refusal
    upstream: Refusal

    def kind(self):
        if self.slag and self.slag.is_broken:
            return "slag breaks"
        if self.upstream and self.upstream.is_broken:
            return "upstream breaks"
        if self.slag and self.upstream:
            return "both refuse"
        return "only slag refuses" if self.slag else "only upstream refuses" if self.upstream else "both accept"


KINDS = ["both accept", "both refuse", "only upstream refuses", "only slag refuses", "upstream breaks", "slag breaks"]


# What the file keeps of upstream's reasons.
REFUSED = Refusal("", "refuses")


def refusal(inside, number, message):
    # Upstream reports an exception of its own as an error with the number E99997.
    return Refusal(number or "", message, inside == "internal " or number == "E99997")


def refusals(compiler, prelude, texts, folder, asked=None):
    """Why a compiler refuses some of the questions, by their places in the list. It accepts the others, all in one file."""
    left, found = list(range(len(texts))) if asked is None else asked, {}
    while left:
        file, starts = prelude, []
        for i in left:
            starts.append(file.count("\n") + 1)
            file += f"{texts[i]}\n{END}\n".replace("@", f"_{i}")
        (folder / FILE).write_text(file)
        how, said = ask(compiler, folder / FILE, "-no-codegen")
        if how == "accepts":
            break
        new = {}
        for inside, number, message, line in ERROR.findall(said) if how == "refuses" else ():
            if line and int(line) >= starts[0]:
                i = left[bisect.bisect_right(starts, int(line)) - 1]
                new.setdefault(i, refusal(inside, number, message))
        if not new and len(left) == 1:
            first = ERROR.search(said) if how == "refuses" else None
            # The rest of what it says is different in every run.
            end = re.search(r"panicked at [^\n]*\n[^\n]*|error\[S0002\][^\n]*", said)
            unknown = Refusal("", " ".join([f"{how}:", *end[0].split()]) if end else how, how != "refuses")
            new[left[0]] = refusal(*first.groups()[:3]) if first else unknown
        elif not new:
            # Nothing says which question it is, so smaller files have to.
            middle = len(left) // 2
            for part in left[:middle], left[middle:]:
                new.update(refusals(compiler, prelude, texts, folder, part))
            if how not in ("refuses", "does not end") and not any(r.is_broken for r in new.values()):
                new[left[0]] = Refusal("", f"{how}, but only together with the questions behind it", True)
            return {**found, **new}
        found.update(new)
        left = [i for i in left if i not in new]
    return found


def hash_of(table, questions):
    """What the answers of upstream depend on."""
    pinned = (ROOT / "conformance/pinned.tsv").read_text(encoding="utf-8")
    release = re.search(r"(?m)^release\t.*", pinned)[0]
    return hashlib.sha256(json.dumps([release, table.PRELUDE, questions]).encode()).hexdigest()


def kept_answers():
    """The lines of the file with upstream's answers, by the names of the tables."""
    lines = ANSWERS.read_text(encoding="ascii").splitlines() if ANSWERS.exists() else []
    return {line.split("\t")[0]: line for line in lines}


def upstream_accepts(name, table, questions):
    """What upstream has said about each question, or nothing if it has been asked others."""
    line = kept_answers().get(name)
    if not line or line.split("\t")[1] != hash_of(table, questions):
        return None
    return [answer == "1" for answer in zlib.decompress(base64.b85decode(line.split("\t")[2])).decode()]


def keep_answers(name, table, rows):
    answers = "".join("0" if row.upstream else "1" for row in rows)
    packed = base64.b85encode(zlib.compress(answers.encode(), 9)).decode()
    lines = kept_answers()
    lines[name] = "\t".join([name, hash_of(table, [(row.place, row.what, row.text) for row in rows]), packed])
    ANSWERS.write_text("".join(f"{lines[name]}\n" for name in TABLES if name in lines), encoding="ascii")


def compare(args, table, questions, accepted):
    """What both compilers say about each question. Upstream is asked if nobody knows what it accepts."""

    def answers(start):
        part = questions[start : start + table.BATCH]
        with tempfile.TemporaryDirectory() as temporary:
            folder, texts = pathlib.Path(temporary), [text for *_, text in part]

            def ask_all(compiler):
                return refusals(compiler, table.PRELUDE, texts, folder)

            def ask_alone(compiler, i):
                return refusals(compiler, table.PRELUDE, [texts[i]], folder).get(0)

            ours = ask_all(args.slagc)
            if accepted:
                theirs = {i: REFUSED for i in range(len(part)) if not accepted[start + i]}
                # Another question can be the reason why slag refuses this one.
                for i in [i for i, why in ours.items() if i not in theirs and not why.is_broken]:
                    ours[i] = ask_alone(args.slagc, i)
                return [Row(*question, ours.get(i), theirs.get(i)) for i, question in enumerate(part)]
            theirs = ask_all(args.slangc)
            seen_syntax = False
            for i in range(len(part)):
                is_syntax = i in ours and i in theirs and any(r[i].number.startswith("E2") for r in (ours, theirs))
                is_broken = any(i in r and r[i].is_broken for r in (ours, theirs))
                # Another question can be the reason for a difference, so this one is asked again alone.
                # A parser that does not know a word can take the next one for a new name, and then no other question may use it.
                if not is_broken and ((i in ours) != (i in theirs) or is_syntax and seen_syntax):
                    ours[i], theirs[i] = ask_alone(args.slagc, i), ask_alone(args.slangc, i)
                seen_syntax |= is_syntax
            return [Row(*question, ours.get(i), theirs.get(i)) for i, question in enumerate(part)]

    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        return [row for rows in pool.map(answers, range(0, len(questions), table.BATCH)) for row in rows]


def rules(rows, compiler):
    """The rows by what this compiler says, without what is different in every question, and by the place. The largest group comes first."""
    groups = collections.defaultdict(list)
    for row in rows:
        why = getattr(row, compiler)
        message = re.sub(r"\b\d+\b", "N", re.sub(r"'[^']*'|\([^)]*\)", "'…'", why.words))
        groups[row.place, f"{why.number}: {message}" if why.number else message].append(row)
    return sorted(groups.items(), key=lambda g: -len(g[1]))


def report(name, rows, is_kept):
    """Shows how often there was each answer, and the rules behind the differences. Gives whether slag is wrong.

    Nobody has kept upstream's reasons, so they are shown only when it has been asked."""
    by_kind = {kind: [row for row in rows if row.kind() == kind] for kind in KINDS}
    print(f"{name}: {len(rows)} questions")
    for kind, some in by_kind.items():
        print(f"{len(some):8} {kind}")
    known, new = collections.Counter(), []
    for row in by_kind["only slag refuses"]:
        reason = next((why for pattern, why in KNOWN.items() if re.search(pattern, f"{name}: {row.place} | {row.what}")), None)
        if reason:
            known[reason] += 1
        else:
            new.append(row)
    for kind, some, compiler in (
        ("only upstream refuses", by_kind["only upstream refuses"], "upstream"),
        ("upstream breaks", by_kind["upstream breaks"], "upstream"),
        ("only slag refuses", new, "slag"),
        ("slag breaks", by_kind["slag breaks"], "slag"),
    ):
        groups = [] if is_kept and compiler == "upstream" else rules(some, compiler)
        if groups:
            print(f"  {kind}, by {len(groups)} rules:")
        for (place, message), found in groups:
            examples = [row.what for row in found[:: -(-len(found) // 3)]]
            print(f"{len(found):8} {place}: {message}, as in {'; '.join(examples)}")
    accepted = {row.place for row in rows if row.kind() != "both refuse"}
    silent = [place for place in dict.fromkeys(row.place for row in rows) if place not in accepted]
    if silent:
        print(f"{len(silent):8} places say nothing, because both refuse all questions there: {', '.join(silent)}")
    for reason, count in known.items():
        print(f"{count:8} only slag refuses, and this is known: {reason}")
    return bool(new or by_kind["slag breaks"])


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
        accepted = None if args.ask_upstream else upstream_accepts(name, table, questions)
        if not accepted and not args.ask_upstream:
            sys.exit(f"{ANSWERS.relative_to(ROOT)} has no answers to these questions of '{name}', so `--ask-upstream` has to ask for them")
        rows = compare(args, table, questions, accepted)
        if args.ask_upstream:
            keep_answers(name, table, rows)
        is_wrong |= report(name, rows, bool(accepted))
        sys.stdout.flush()
        different = [row for row in rows if row.kind() not in ("both accept", "both refuse")]
        kept[name] = {"prelude": table.PRELUDE, "questions": len(rows), "differences": [dataclasses.asdict(row) for row in different]}
    if args.out:
        args.out.write_text(json.dumps(kept, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    sys.exit(is_wrong)


if __name__ == "__main__":
    main()
