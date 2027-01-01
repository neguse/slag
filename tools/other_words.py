"""Changes a program once more for `tools/mixed_values.py`, so that its values show who is wrong, or that nobody is.

If slag and upstream give a program other values, that alone does not say which of them is wrong.
But if upstream gives the values of slag as soon as the program says the same in other words, it contradicts itself.
And if something changes the values that must not matter, nothing says what they have to be.

Each function takes a program with its parts, as `tools/mixed.py` makes it, and gives changes: where something else stands, and what.
"""

import itertools
import re

NAME = re.compile(r"[A-Za-z_]\w*")
GIVEN = re.compile(r"\b(?:ForwardDerivative|BackwardDerivative|PrimalSubstitute)(?:Of)?\s*\(")
NUMBER = re.compile(r"(?:\d+\.\d*|\.\d+|\d+(?=[eE]))(?:[eE][+-]?\d+)?([fFhHlL]*)")
# The buffer that `trace` writes to. The job has to have it.
ROUNDS = "roundsOfLoops"


def arguments(text, start=0):
    """What stands between the commas from there on, up to the bracket that closes the one before. And where this bracket is."""
    found, depth = [], 0
    for i in range(start, len(text)):
        depth += (text[i] in "([{") - (text[i] in ")]}")
        if depth < 0 or text[i] == "," and depth == 0:
            found.append(text[start:i].strip())
            start = i + 1
        if depth < 0:
            return found, i
    return found, len(text)


def inside(s, letter, outer):
    """The parts with a letter that lie in another part."""
    return [p for p in s.parts[letter] if outer.start <= p.start and p.end <= outer.end and p != outer]


# The rest of this part says the same as the program, each for a row of the table in `docs/conformance.md`.
# Most changes only keep the values of some programs. So slag has to give the same values as before, or the change does not count.


def parameters(s):
    """A parameter is not `constexpr` or `static`. Otherwise upstream takes its derivative for 0."""
    words = [w for p in s.parts["p"] for w in inside(s, "w", p)]
    return [(w.start, w.end, "") for w in words if s.cut(w) in ("constexpr", "static", "const")]


def defaults(s):
    """The default of a generic parameter asks a question instead of converting to `bool`, which upstream forgets there."""
    form = re.compile(r"\(bool\)\s*(\w+|\([^()]*\))|\bbool(\([^()]*\))")
    found = ((g.start, m) for g in s.parts["g"] for m in form.finditer(s.cut(g)))
    return [(at + m.start(), at + m.end(), f"({m[1] or m[2]} != 0 ? 1 : 0)") for at, m in found]


def assignments(s):
    """A new value has a part with the derivative 0. If it has none at all, upstream keeps that of the old value."""
    found = []
    for o in s.parts["o"]:
        around = [e for e in s.parts["e"] if e.start < o.start and o.end < e.end]
        if s.cut(o) == "=" and around:
            one = min(around, key=lambda e: e.end - e.start)
            old, new = s.text[one.start : o.start].strip(), s.text[o.end : one.end].strip()
            found.append((o.end, one.end, f" (({new}) + ({old}) * 0.0)"))
    return found


def structs(s):
    """A generic struct has a field of each type that it takes. Without one, upstream takes it for the same type as with other arguments."""
    found = []
    for d in s.parts["d"]:
        start = s.text.find("{", d.start, d.end) + 1
        if d.word.startswith("Struct:") and start:
            names = [g.word.split(":")[1] for g in inside(s, "g", d) if g.word.startswith("TypeParam:") and g.start < start]
            found += [(start, start, f" {name} used{name};") for name in names]
    return found


def statics(s):
    """A variable of a function is only `static`. If it is `const` too, upstream reads it without a value, or calculates it again each time."""
    return [(w.start, w.end, "") for w in s.parts["w"] if w.body >= 0 and s.cut(w) == "const" and re.search(r"\bstatic\s+$", s.text[: w.start])]


def forwards(s):
    """A derivative backwards comes from those forwards, one for each argument. Upstream makes them in another way.

    If somebody gives a function its derivative, the two directions may have other values on purpose."""
    found = []
    if GIVEN.search(s.text):
        return found
    for one in s.parts["s"]:
        call = re.fullmatch(r"(?:__)?bwd_diff\s*\(([^()]*)\)\s*\((.*\))\s*;", s.cut(one), re.DOTALL)
        if not call:
            continue
        *args, seed = arguments(call[2])[0]
        names = [a for a in args if NAME.fullmatch(a)]
        # The text does not show which names are pairs, and the others cannot be read like one.
        for count in range(len(names), 0, -1):
            for pairs in itertools.combinations(names, count):
                lines = []
                for name in pairs:
                    given = [f"diffPair({a}.p, {1.0 if a == name else 0.0})" if a in pairs else a for a in args]
                    lines.append(f"let d_{name} = fwd_diff({call[1]})({', '.join(given)}).d * ({seed});")
                lines += [f"{name} = diffPair({name}.p, d_{name});" for name in pairs]
                found.append((one.start, one.end, " ".join(["{", *lines, "}"])))
    return found


# The next one says what upstream does instead of what the program says. So here slag has to give the values of upstream.


def masks(s):
    """All threads take part. In HLSL, upstream does not look at the masks."""
    firsts = (a for a in s.parts["r"] if a.word.startswith("0/"))
    return [(a.start, a.end, "WaveGetActiveMask()") for a in firsts if re.search(r"\bWaveMask\w+\s*\(\s*$", s.text[: a.start])]


# The rest changes something that must not matter.


def rounds(s):
    """Loops may go on for longer than they say. Upstream's guide does not define what more rounds than these give."""
    found = []
    for m in re.finditer(r"\bMaxIters\s*\(", s.text):
        found.append((m.end(), arguments(s.text, m.end())[1], "40000"))
    return found


def digits(s):
    """Numbers with a fraction are a little greater, which only shows where the last digits decide about everything."""
    numbers = [(e, NUMBER.fullmatch(s.cut(e))) for e in s.parts["e"]]
    return [(e.start, e.end, f"({m[0]} * 1.0000002{m[1]})") for e, m in numbers if m]


def divisors(s):
    """Nothing is divided by zero. What a derivative is where it would be is open, and each compiler leaves out other parts of it."""
    found = []
    for o in s.parts["o"]:
        after = [e for e in s.parts["e"] if e.start >= o.end and not s.text[o.end : e.start].strip()]
        if s.cut(o) == "/" and after:
            one = max(after, key=lambda e: e.end - e.start)
            found += [(one.start, one.end, "1")] if re.fullmatch(r"[(\s]*0(?:\.0*)?[a-zA-Z]*[)\s]*", s.cut(one)) else []
    return found


def sums(s):
    """Derivatives of an own type are added the other way round. Nothing says in which order this happens."""
    found = []
    for d in s.parts["d"]:
        given = inside(s, "p", d) if d.word == "Func:dadd" else []
        if len(given) == 2:
            found += [(a.start, a.end, s.cut(b)) for a, b in (given, given[::-1])]
    return found


def endings(s):
    """Functions that end without a result give a variable that nothing has set. Or, for a type without such variables, they have none."""
    variables, nothing = [], []
    for d in s.parts["d"]:
        names = [n for n in s.parts["n"] if d.start <= n.start < d.end and n.word == d.word]
        if not d.word.startswith("Func:") or not names or s.text[d.end - 1] != "}":
            continue
        types = [t for t in s.parts["t"] if d.start <= t.start < t.end <= names[0].start and not s.text[t.end : names[0].start].strip()]
        given = max(types, key=lambda t: t.end - t.start, default=None)
        if given and s.cut(given) != "void":
            variables.append((d.end - 1, d.end - 1, f" {{ {s.cut(given)} missing; return missing; }} "))
            if not re.search(r"\breturn\b", s.text[names[0].end : d.end]):
                nothing.append((given.start, given.end, "void"))
    return [changes for changes in (variables, nothing) if changes]


def trace(s):
    """Every loop writes to a buffer in each round, so that no compiler may leave out one that does not end."""
    found = [(len(s.text), len(s.text), f"\nRWStructuredBuffer<uint> {ROUNDS};\n")]
    for loop in s.parts["s"]:
        word = re.match(r"(for|while|do)\b", s.cut(loop))
        bodies = [b for b in inside(s, "s", loop) if word and (word[1] == "do" or b.end == loop.end)]
        if bodies:
            body = max(bodies, key=lambda b: b.end - b.start)
            found += [(body.start, body.start, f"{{ {ROUNDS}[0] = {ROUNDS}[0] + 1; "), (body.end, body.end, " }")]
    return found
