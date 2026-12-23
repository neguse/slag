#!/usr/bin/env python3
"""Writes crates/slag-ir/src/caps_table.rs from the file in which upstream defines its capabilities.

Usage: python3 tools/capabilities.py

The definitions are in tools/capabilities. They come from source/slang of https://github.com/shader-slang/slang,
which has the same license as this repository.
"""
import os
import re

HERE = os.path.dirname(os.path.abspath(__file__))
SOURCE = os.path.join(HERE, "capabilities", "slang-capabilities.capdef")
OUT = os.path.join(HERE, "..", "crates", "slag-ir", "src", "caps_table.rs")

HEAD = """\
// Made by tools/capabilities.py. Change that script instead of this file.
//
// The data comes from slang-capabilities.capdef of https://github.com/shader-slang/slang,
// which is licensed under Apache-2.0 WITH LLVM-exception.

//! The names of capabilities and what each stands for.
//!
//! An atom is one feature. Targets and stages are atoms too, but sets keep them apart from the others.
"""


class Def:
    def __init__(self, kind, name, terms, number):
        self.kind, self.name, self.terms, self.number = kind, name, terms, number
        # Which of the two abstract names this atom is a case of.
        self.base = next((t for term in terms for t in term if t in ("target", "stage")), None)
        # Alternatives, each a set of atoms that are needed together.
        self.forms = []


def read():
    with open(SOURCE, encoding="utf-8") as f:
        text = re.sub(r"//.*", "", f.read())
    defs = {}
    for kind, name, expr in re.findall(r"(def|alias|abstract)\s+(\w+)\s*(?:[:=]\s*([^;]*))?;", text):
        terms = [[a.strip() for a in t.split("+")] for t in expr.split("|")] if expr else []
        defs[name] = Def(kind, name, terms, len(defs))
    return defs


def evaluate(defs):
    """Finds the alternatives of every name, in the way of upstream's generator, whose order of steps decides the result."""

    def key(form, base):
        return next((a for a in form if defs[a].base == base), None)

    def possible(form):
        return all(sum(defs[a].base == base for a in form) < 2 for base in ("target", "stage"))

    def join(left, right):
        if not left or not right:
            return left or right
        out = []
        for form in (a | b for a in left for b in right):
            if not possible(form):
                continue
            weaker = [f for f in out if f <= form]
            if weaker:
                out = [f for f in out if f not in weaker] + [form]
            elif not any(form <= f for f in out):
                out.append(form)
        assert out, "a definition joins what excludes each other"
        return out

    def overlap(a, b):
        return all(None in (x := {key(a, base), key(b, base)}) or len(x) == 1 for base in ("target", "stage"))

    def without_weaker(forms):
        return [f for i, f in enumerate(forms) if not any(f < g or f == g and i > j for j, g in enumerate(forms))]

    for d in defs.values():
        value = []
        for term in d.terms:
            product = []
            for name in term:
                product = join(product, defs[name].forms)
            later = []
            for form in product:
                if any(form <= f for f in value):
                    continue
                same = next((f for f in value if overlap(f, form)), None)
                if same is None:
                    value.append(form)
                else:
                    later.append(same | form)
            if later:
                value = without_weaker(value + later)
        d.forms = join([frozenset([d.name])] if d.kind == "def" else [], value)


def cells(d, defs, targets, stages):
    """The atoms that each target needs in each stage. A form without a target or stage holds for all of them."""
    out = {}
    for form in d.forms:
        own_target = [t for t in targets if t in form]
        own_stage = [s for s in stages if s in form]
        for t in own_target or targets:
            for s in own_stage or stages:
                full = form | defs[t].forms[0] | defs[s].forms[0]
                out[t, s] = out.get((t, s), frozenset()) | full
    return out


def main():
    defs = read()
    evaluate(defs)
    targets = [d.name for d in defs.values() if d.base == "target"]
    stages = [d.name for d in defs.values() if d.base == "stage"]
    atoms = [d.name for d in defs.values() if d.kind == "def" and d.base is None]
    bit = {a: i for i, a in enumerate(atoms)}
    words = (len(atoms) + 63) // 64
    assert len(targets) <= 16 and len(stages) <= 16

    sets, rows, names = [], [], []
    found_sets, found_rows = {}, {}

    def set_number(needed):
        value = sum(1 << bit[a] for a in needed if a in bit)
        if value not in found_sets:
            found_sets[value] = len(sets)
            sets.append([value >> (64 * i) & (1 << 64) - 1 for i in range(words)])
        return found_sets[value]

    for d in defs.values():
        if d.kind == "abstract":
            continue
        by_target = {}
        for (t, s), needed in cells(d, defs, targets, stages).items():
            groups = by_target.setdefault(t, {})
            n = set_number(needed)
            groups[n] = groups.get(n, 0) | 1 << stages.index(s)
        merged = {}
        for t, groups in by_target.items():
            for n, mask in groups.items():
                merged[mask, n] = merged.get((mask, n), 0) | 1 << targets.index(t)
        row = tuple(sorted((t, mask, n) for (mask, n), t in merged.items()))
        if row not in found_rows:
            found_rows[row] = len(rows)
            rows.extend(row)
        names.append((d.name, found_rows[row], len(row)))
    names.sort()
    number = {name: i for i, (name, _, _) in enumerate(names)}

    def table(name, doc, ty, items):
        lines, line = [], "   "
        for s in (f" {i}," for i in items):
            if len(line) + len(s) > 140:
                lines.append(line)
                line = "   "
            line += s
        lines.append(line)
        body = "\n".join(lines)
        return f"/// {doc}\n#[rustfmt::skip]\npub static {name}: [{ty}; {len(items)}] = [\n{body}\n];"

    def tuples(items):
        return ["(" + ", ".join(map(str, i)) + ")" for i in items]

    out = [
        HEAD,
        "/// How many words a set of atoms has.",
        f"pub const WORDS: usize = {words};\n",
        table("NAMES", "Every name in the order of its bytes, with the start and the length of its part of `ROWS`.",
              "(&str, u16, u8)", [f'("{n}", {a}, {k})' for n, a, k in names]),
        "",
        table("ROWS", "What names need: the targets as bits, the stages as bits, and the number of the atoms in `SETS`.",
              "(u16, u16, u16)", tuples(rows)),
        "",
        table("SETS", "Sets of atoms. Bit `i` is the atom `ATOMS[i]`.",
              "[u64; WORDS]", ["[" + ", ".join(hex(w) if w else "0" for w in s) + "]" for s in sets]),
        "",
        table("ATOMS", "The atoms by number, each as its place in `NAMES`.", "u16", [number[a] for a in atoms]),
        "",
        table("TARGETS", "The targets by number, each as its place in `NAMES`.", "u16", [number[a] for a in targets]),
        "",
        table("STAGES", "The stages by number, each as its place in `NAMES`.", "u16", [number[a] for a in stages]),
    ]
    with open(OUT, "w", encoding="utf-8") as f:
        f.write("\n".join(out) + "\n")


if __name__ == "__main__":
    main()
