#!/usr/bin/env python3
"""Shows that `tools/mixed_values.py` tells mistakes of slag, whatever reasons it knows for values that differ.

    python3 tools/mistakes.py [--slagc <path>] [--slangc <path>] [--keep <folder>]

Each program below has a place that a compiler can misread without a word, and then computes something else.
Here slag misreads it: whenever the tool runs the program with slag, also in other words, slag gets what the mistake makes of it.
Upstream gets the program as it is.
Then the tool has to say that nothing explains the values.
If one of its rules explains them, it would also take a real mistake of slag for something else, and nobody would look at it.

All programs have a part in common in which every rule finds something to change, so that each has its chance to be wrong.

Without `--slagc`, this tool builds what it needs. The folder of another one has to hold all that `tools/mixed_values.py` asks for.
Upstream's compiler is in the folder SLANG_BIN if no other is given.
The exit code is 1 when a mistake would not be told, or when a rule has nothing to change here.
"""

import argparse
import concurrent.futures
import dataclasses
import math
import os
import pathlib
import struct
import sys
import tempfile

import mixed
import mixed_values
import other_words
import seeds

JOB = """slag-job 1
entry computeMain
dispatch 1 1 1
buffer outputBuffer 4 4 - - out 0 0 0 0
buffer others 4 12 - - out 0 0 0 0 0 0 0 0 0 0 0 0
"""
# Slag and upstream give this the same values. A rule that only looks at whether something has changed would take them for a reason.
COMMON = """
RWStructuredBuffer<float> outputBuffer;
RWStructuredBuffer<float> others;

float halved(const float x) { static const float half = 0.5; return x * half; }
int chosen<let N : int, let M : int = (bool)(N) ? 1 : 0>() { return M; }
struct Box<T> { T value; }
float answered(bool isAsked) { if (isAsked) return 1.5; }
float nearly() { return 0.3; }
void discarded() { discard; }
[Differentiable] float powered(float x) { float y = 1.0; [MaxIters(4)] for (int i = 0; i < 3; i++) y = y * x; return y; }
struct Steps : IDifferentiable
{
    typealias Differential = Steps;
    float by;
    [Differentiable] static Steps dzero() { return { 0.0 }; }
    [Differentiable] static Steps dadd(Steps a, Steps b) { return { a.by + b.by }; }
}

void fillOthers()
{
    Box<float> box;
    box.value = 2.5;
    var x = diffPair(2.0);
    bwd_diff(powered)(x, 1.0);
    float unset;
    others[0] = halved(3.0);
    others[1] = chosen<1>();
    others[2] = box.value;
    others[3] = answered(true);
    others[4] = nearly();
    others[5] = x.d;
    others[6] = WaveMaskSum(WaveGetActiveMask(), 1.0);
    others[7] = min(1.0 / 0.0, 4.0);
    others[8] = float(sizeof(float));
    others[9] = unset;
    others[10] = box.value / (box.value - 2.5);
    others[11] = int(others[4] * 10.0);
}
"""
# Another last digit, so that the rule for these has its turn.
NEARLY = {"float nearly() { return": "float nearly() { return 1.0000001 *"}


@dataclasses.dataclass(frozen=True)
class Mistake:
    # What slag does then.
    what: str
    declarations: str
    statements: str
    # What slag reads in other places of the program. No rule may change these places, because the mistake would be gone.
    instead: dict
    # What `outputBuffer` starts with, and what it starts with if slag makes the mistake. Without these, slag does not end.
    right: tuple
    wrong: tuple = ()
    # Another buffer, for a mistake that does not show in the others.
    buffer: str = ""

    def text(self):
        return f"{COMMON}{self.declarations}\n[numthreads(1, 1, 1)]\nvoid computeMain()\n{{\n    fillOthers();\n{self.statements}}}\n"


CALLED = """
static int calls = 0;
int called() { calls += 1; return calls; }
"""
TWICE = {"calls += 1": "calls += 2"}
KEPT = """
interface IKind { int kind(); }
struct One : IKind { int a; int b; int kind() { return a; } }
struct Kept { IKind what; float after; float2 last; }
RWStructuredBuffer<Kept> kept;
"""
WRITTEN = """    One one = { 3, 4 };
    Kept some;
    some.what = one;
    some.after = 5.0;
    some.last = float2(6.0, 7.0);
    kept[1] = some;
    outputBuffer[0] = some.after;
"""
HOLDER = f"buffer kept 44 2 - - out{' 0' * 22}\n"
MISTAKES = {
    "static": Mistake(
        "a 'static' variable of a function gets its value before the function runs",
        """
static float state = 1.0;
float first() { static float kept = state; return kept; }
""",
        """    state = 5.0;
    outputBuffer[0] = first();
""",
        {"float first()": "static float early = state; float first()", "kept = state": "kept = early"},
        right=(5,),
        wrong=(1,),
    ),
    "constant": Mistake(
        "a constant of a type keeps its value when the variable changes that it follows from",
        """
static float seed = 1.0;
struct Scale { static const float next = seed + seed; }
""",
        """    outputBuffer[0] = Scale.next;
    seed = 10.0;
    outputBuffer[1] = Scale.next;
""",
        {"struct Scale {": "static float early = seed; struct Scale {", "next = seed + seed": "next = early + early"},
        right=(2, 20),
        wrong=(2, 2),
    ),
    "comma": Mistake(
        "an assignment before a comma runs twice",
        CALLED,
        """    float a = 0.0;
    float b = (a = called(), 7.0);
    outputBuffer[0] = a;
    outputBuffer[1] = b;
""",
        TWICE,
        right=(1, 7),
        wrong=(2, 7),
    ),
    "default": Mistake(
        "the default of the first parameter is calculated twice",
        f"{CALLED}int tenfold(int x = called()) {{ return x * 10; }}\n",
        "    outputBuffer[0] = tenfold();\n",
        TWICE,
        right=(10,),
        wrong=(20,),
    ),
    "list": Mistake(
        "a comparison of a vector with a list asks about all numbers at once",
        "",
        """    float3 v = float3(1.0, 2.0, 3.0);
    float3 w = float3(1.0, 5.0, 3.0);
    bool3 same = { v } == w;
    outputBuffer[0] = same.x;
    outputBuffer[1] = same.y;
    outputBuffer[2] = same.z;
""",
        {"{ v } == w": "all(v == w)"},
        right=(1, 0, 1),
        wrong=(0, 0, 0),
    ),
    "derivative of a derivative": Mistake(
        "the derivative that somebody gives for a derivative is not used",
        """
[ForwardDerivative(squareForward)]
[BackwardDerivative(squareBackward)]
float square(float x) { return x * x; }
void squareBackward(inout DifferentialPair<float> x, float d) { x = diffPair(x.p, 2.0 * x.p * d); }
[BackwardDerivative(squareForwardBackward)]
DifferentialPair<float> squareForward(DifferentialPair<float> x) { return diffPair(x.p * x.p, 2.0 * x.p * x.d); }
void squareForwardBackward(inout DifferentialPair<DifferentialPair<float>> x, DifferentialPair<float>.Differential d)
{
    x = diffPair(x.p, DifferentialPair<float>.Differential(50.0 * d.d, 7.0 * d.d));
}
[Differentiable] float slope(float x) { return fwd_diff(square)(diffPair(x, 1.0)).d; }
""",
        """    var x = diffPair(3.0);
    bwd_diff(slope)(x, 1.0);
    outputBuffer[0] = x.d;
""",
        {"[BackwardDerivative(squareForwardBackward)]": "[Differentiable]"},
        right=(50,),
        wrong=(2,),
    ),
    "derivative with a pack": Mistake(
        "a derivative is not used because nothing says what its pack is",
        """
[Differentiable] float cubed(float x) { return x * x * x; }
[BackwardDerivativeOf(cubed)]
void cubedBackward<each T>(inout DifferentialPair<float> x, float d) { x = diffPair(x.p, 100.0 * d); }
""",
        """    var x = diffPair(3.0);
    bwd_diff(cubed)(x, 1.0);
    outputBuffer[0] = x.d;
""",
        {"[BackwardDerivativeOf(cubed)]": ""},
        right=(100,),
        wrong=(27,),
    ),
    "derivative for all arguments": Mistake(
        "a derivative is only used for the defaults of the generic parameters of its function",
        """
[Differentiable] float scaled<let N : int = 4>(float x) { return x * N; }
[BackwardDerivativeOf(scaled)]
void scaledBackward<let N : int>(inout DifferentialPair<float> x, float d) { x = diffPair(x.p, 50.0 * d); }
""",
        """    var x = diffPair(2.0);
    bwd_diff(scaled<7>)(x, 1.0);
    outputBuffer[0] = x.d;
""",
        {"[BackwardDerivativeOf(scaled)]": ""},
        right=(50,),
        wrong=(7,),
    ),
    "derivative with a default": Mistake(
        "a derivative is not used because of the default of a generic parameter that its function does not have",
        """
[Differentiable] float plain(float x) { return x; }
[BackwardDerivativeOf(plain)]
void plainBackward<T : IFloat = int>(inout DifferentialPair<float> x, float d) { x = diffPair(x.p, 30.0 * d); }
""",
        """    var x = diffPair(2.0);
    bwd_diff(plain)(x, 1.0);
    outputBuffer[0] = x.d;
""",
        {"[BackwardDerivativeOf(plain)]": ""},
        right=(30,),
        wrong=(1,),
    ),
    "derivative without a number": Mistake(
        "a derivative is not used at a place where there is none",
        """
[Differentiable] float inverse(float x) { return 1.0 / x; }
[BackwardDerivativeOf(inverse)]
void inverseBackward(inout DifferentialPair<float> x, float d) { x = diffPair(x.p, d / x.p); }
""",
        """    var x = diffPair(outputBuffer[3]);
    bwd_diff(inverse)(x, 1.0);
    outputBuffer[0] = x.d;
""",
        {"[BackwardDerivativeOf(inverse)]": ""},
        right=(math.inf,),
        wrong=(-math.inf,),
    ),
    "constructor": Mistake(
        "the fields come before a generic constructor in an extension",
        """
struct Made { int value = 3; }
extension Made { __init<let N : int = 7>() { value = N; } }
""",
        """    Made made = {};
    outputBuffer[0] = made.value;
""",
        {"let N : int = 7": "let N : int = 3"},
        right=(7,),
        wrong=(3,),
    ),
    "size": Mistake(
        "'sizeof' counts four bytes for a 'bool' in a generic function, although no field depends on its parameters",
        """
struct Flag<T> { int a; bool b; }
int sized<T>() { return sizeof(Flag<T>); }
""",
        "    outputBuffer[0] = sized<int>();\n",
        {"return sizeof(Flag<T>)": "return 8"},
        right=(5,),
        wrong=(8,),
    ),
    "limit": Mistake(
        "a comparison leaves out its limit",
        "",
        """    float2 at = float2(2.0, 2.0);
    outputBuffer[0] = at.x <= at.y ? 1.0 : 5.0;
""",
        {"at.x <= at.y": "at.x < at.y"},
        right=(1,),
        wrong=(5,),
    ),
    "division": Mistake(
        "a division by the wrong number gives infinity",
        "",
        """    float2 by = float2(4.0, 0.0) + outputBuffer[3];
    outputBuffer[0] = by.x / by.x;
""",
        {"/ by.x": "/ by.y"},
        right=(1,),
        wrong=(math.inf,),
    ),
    "side of zero": Mistake(
        "infinity has the wrong sign",
        "",
        """    float2 by = float2(4.0, 0.0) + outputBuffer[3];
    outputBuffer[0] = by.x / by.y;
""",
        {"by.x / by.y": "-by.x / by.y"},
        right=(math.inf,),
        wrong=(-math.inf,),
    ),
    "no number": Mistake(
        "what should be infinity is no number",
        "",
        """    float2 by = float2(4.0, 0.0) + outputBuffer[3];
    outputBuffer[0] = max(by.x / by.y, 9.0);
""",
        {"by.x / by.y": "by.y / by.y"},
        right=(math.inf,),
        wrong=(9,),
    ),
    "beside no number": Mistake(
        "a small number is wrong in a buffer that also holds NaN",
        "",
        """    float3 by = float3(4.0, 0.0, 0.005) + outputBuffer[3];
    outputBuffer[0] = by.z;
    outputBuffer[1] = by.y / by.y;
""",
        {"by.z": "by.z * 0"},
        right=(struct.unpack("f", struct.pack("f", 0.005))[0],),
        wrong=(0,),
    ),
    "question": Mistake(
        "'isnan' asks something else",
        "",
        """    float2 by = float2(4.0, 0.0) + outputBuffer[3];
    outputBuffer[0] = isnan(by.y / by.y) ? 1.0 : 5.0;
""",
        {"isnan(": "isinf("},
        right=(1,),
        wrong=(5,),
    ),
    "behind no number": Mistake(
        "what only happens after a comparison with NaN is wrong",
        "",
        """    float2 by = float2(4.0, 0.0) + outputBuffer[3];
    outputBuffer[0] = by.y / by.y < by.x ? 1.0 : by.x;
""",
        {": by.x": ": by.y"},
        right=(4,),
        wrong=(0,),
    ),
    "behind the last digits": Mistake(
        "what only happens below a tiny limit is wrong",
        "",
        """    float2 by = float2(4.0, 0.0) + outputBuffer[3];
    outputBuffer[0] = by.y < 1e-6 ? by.x : 1.0;
""",
        {"? by.x": "? by.y"},
        right=(4,),
        wrong=(0,),
    ),
    "double": Mistake(
        "a number of type 'double' is only as exact as a 'float'",
        "",
        """    double tenth = 0.1L;
    outputBuffer[0] = tenth * 10.0L == 1.0L ? 1.0 : 5.0;
""",
        {"double tenth =": "double tenth = (float)"},
        right=(1,),
        wrong=(5,),
    ),
    "behind a missing result": Mistake(
        "a sum is wrong in a function that ends without a result, after which upstream stops",
        "[ForceInline] int counted(float x) { outputBuffer[0] += x; }\n",
        """    counted(1.0);
    counted(2.0);
""",
        {"outputBuffer[0] += x": "outputBuffer[0] += x + x"},
        right=(1,),
        wrong=(6,),
    ),
    "place behind an interface": Mistake(
        "a field lies at the wrong place behind a value of an interface",
        KEPT,
        WRITTEN,
        {"float after; float2 last;": "float2 last; float after;"},
        right=(5,),
        wrong=(5,),
        buffer=HOLDER,
    ),
    "gap behind an interface": Mistake(
        "a value of an interface takes too much room",
        KEPT,
        WRITTEN,
        {"IKind what; float after;": "IKind what; float gap; float after;"},
        right=(5,),
        wrong=(5,),
        buffer=HOLDER,
    ),
    "value of an interface": Mistake(
        "a value of an interface holds a wrong number",
        KEPT,
        WRITTEN,
        {"{ 3, 4 }": "{ 3, 5 }"},
        right=(5,),
        wrong=(5,),
        buffer=HOLDER,
    ),
    "behind a discard": Mistake(
        "a value is wrong that stays because a 'discard' ends the shader",
        """
struct Ended { float at; __init(float x) { at = x; discard; } }
static float2 early = float2(3.0, 4.0);
float ended() { outputBuffer[0] = early.x; return 1.0; }
static float first = ended();
static Ended last = Ended(first);
""",
        """    outputBuffer[0] = last.at;
""",
        {"early.x": "early.y"},
        right=(3,),
        wrong=(4,),
    ),
    "loop": Mistake(
        "a loop goes on although it has an end",
        "",
        """    int sum = 0;
    for (int at = 0; at < 3; at++)
        sum += at;
    outputBuffer[0] = sum;
""",
        {"at++": "at"},
        right=(3,),
    ),
}


class Misreading(mixed_values.Lab):
    """Slag with a mistake."""

    def __init__(self, args, mistake):
        super().__init__(args, {})
        self.instead = mistake.instead | NEARLY

    def run(self, slagc, case, *options):
        # What upstream has made of the program is HLSL.
        if case.path.suffix == ".slang":
            text = case.text
            for old, new in self.instead.items():
                if text.count(old) != 1:
                    sys.exit(f"{case.path} has to have '{old}' once, or slag does not make the mistake there")
                text = text.replace(old, new)
            case = case.other("misread", text)
        return super().run(slagc, case, *options)


def values(answer):
    """What `outputBuffer` holds. Nothing if the program does not end."""
    return tuple(map(mixed_values.number, answer.buffers["outputBuffer"][1])) if answer.buffers else ()


def tried(args, folder, name):
    """What is wrong with the tool or with a program, if anything."""
    mistake = MISTAKES[name]
    lab = Misreading(args, mistake)
    path = folder / f"{name.replace(' ', '-')}.slang"
    path.write_text(mistake.text())
    case = mixed_values.Case(path, mistake.text(), JOB + mistake.buffer, ())
    for who, answer, expected in ("upstream", lab.theirs(case), mistake.right), ("slag", lab.run(lab.slagc, case), mistake.wrong):
        found = values(answer)
        if found[: len(expected)] != expected or not expected and found:
            return f"{who} has {found or answer.said or 'no end'} here, and not {expected or 'no end'}"
    lab.jobs[path] = case.job
    kind, *_ = lab.judge(path, path)
    return None if kind and kind.isupper() else f"the tool says '{kind}'"


def without_work(args, folder):
    """The rules of the tool that find nothing to change in what all programs have in common."""
    path = folder / "common.slang"
    path.write_text(COMMON)
    (source,) = mixed.apart(args.slagc, [path])
    rules = (*mixed_values.SAME, *mixed_values.INSTEAD, *mixed_values.OPEN, other_words.endings, other_words.trace)
    return [rule.__name__ for rule in rules if not rule(source)]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--slagc", type=pathlib.Path)
    parser.add_argument("--slangc", default=os.environ.get("SLANG_BIN") and pathlib.Path(os.environ["SLANG_BIN"]) / "slangc")
    parser.add_argument("--keep", type=pathlib.Path, help="where to leave all files")
    args = parser.parse_args()
    if not args.slangc:
        parser.error("SLANG_BIN has to say where upstream's compiler is")
    args.slagc = args.slagc or pathlib.Path(seeds.built(["mixed_values"], dict(os.environ))[1])
    with tempfile.TemporaryDirectory() as temporary, concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:
        folder = args.keep or pathlib.Path(temporary)
        folder.mkdir(parents=True, exist_ok=True)
        wrong = [f"the rule '{rule}' has nothing to change in COMMON" for rule in without_work(args, folder)]
        for name, said in zip(MISTAKES, pool.map(lambda name: tried(args, folder, name), MISTAKES)):
            print(f"{'WRONG' if said else 'told '}  {MISTAKES[name].what}")
            wrong += [f"{name}: {said}"] if said else []
    for line in wrong:
        print(f"error: {line}", file=sys.stderr)
    return bool(wrong)


if __name__ == "__main__":
    sys.exit(main())
