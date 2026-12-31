//! Programs that are nested or repeated far beyond what anyone writes. None of them may crash or go on forever.

mod common;

use common::{codes, pages, text};
use slag::ir::{Lang, Platform, Stage};
use slag::{Answer, CodeTarget, EntryRequest, Status, Target};
use std::fmt::Write;

/// What a thread has on iOS when nobody asks for more. The same calls need much more without optimization.
const STACK: usize = if cfg!(debug_assertions) {
    4 << 20
} else {
    512 << 10
};

fn on_a_small_stack(f: impl FnOnce() + Send + 'static) {
    // It has no threads, and the only stack is small.
    if cfg!(target_family = "wasm") {
        return f();
    }
    let thread = std::thread::Builder::new().stack_size(STACK).spawn(f);
    thread.unwrap().join().unwrap();
}

/// Compiles a program for every target.
fn compile(source: &str) -> Answer {
    let mut request = common::request("test.slang");
    request.entries.push(EntryRequest {
        module: 0,
        name: text("main"),
        stage: Some(Stage::Compute),
        arguments: Default::default(),
    });
    let targets = [Lang::Spirv, Lang::Metal, Lang::Wgsl, Lang::Glsl, Lang::Hlsl];
    request.targets = targets
        .map(|lang| Target::Code(CodeTarget::new(Platform::new(lang))))
        .into_iter()
        .collect();
    // What a host can ask for on top has to get through the same programs.
    request.checks_uniformity = true;
    request.reports_kept = true;
    common::session(&[("test.slang", source)]).compile(&request)
}

/// A program whose entry point consists of these statements.
fn program(before: &str, statements: &str) -> String {
    format!(
        "RWStructuredBuffer<int> result;
{before}
[shader(\"compute\")][numthreads(1, 1, 1)] void main(uint3 id : SV_DispatchThreadID)
{{
    int x = int(id.x);
    float y = float(x);
    bool b = x > 1;
    {statements}
    result[0] = x + int(y) + int(b);
}}"
    )
}

/// A program with both derivatives of a function of `x` with these statements.
fn both_derivatives(before: &str, statements: &str) -> String {
    program(
        &format!("{before}\n[Differentiable] float f(float x) {{\n{statements}\nreturn x; }}"),
        "var p = diffPair(y); bwd_diff(f)(p, 1); y = p.d + fwd_diff(f)(diffPair(y, 1)).d;",
    )
}

fn repeat(n: usize, f: impl Fn(usize) -> String) -> String {
    (0..n).fold(String::new(), |mut s, i| {
        write!(s, "{}", f(i)).unwrap();
        s
    })
}

/// `open` n times, `inner`, and `close` n times.
fn nest(n: usize, open: &str, inner: &str, close: &str) -> String {
    format!("{}{inner}{}", open.repeat(n), close.repeat(n))
}

/// An interface, two types that conform to it, and a function that gives a value of one of them.
const SHAPES: &str = "interface IShape { int area(); IShape next(); }
struct Square : IShape { int v; int area() { return v; } IShape next() { Line l = { v }; return l; } }
struct Line : IShape { int w; int area() { return 0; } IShape next() { return this; } }
IShape shape(int i) { if (i > 1) { Square s = { i }; return s; } Line l = { i }; return l; }";

/// Many extensions of all types, of which a type can use the last one.
fn general_extensions(n: usize) -> String {
    let more = repeat(n, |i| {
        format!(
            "interface I{i} {{ int g{i}(); }}\ninterface J{i} {{ int h{i}(); }}
extension<T : I{i}> T : J{i} {{ int h{i}() {{ return g{i}() + 1; }} }}\n"
        )
    });
    let last = n - 1;
    format!(
        "{more}struct S : I{last} {{ int v; int g{last}() {{ return v; }} }}
int f<T : J{last}>(T t) {{ return t.h{last}(); }}"
    )
}

/// A type that asks its argument for a constraint and conforms to it.
///
/// The proof of that has the type inside, so in `W<W<W<S>>>` each level has everything below it twice.
const WRAPPED: &str = "interface I { int f(); }
interface J { int j(); }
struct S : I { int v; int f() { return v; } }
struct W<U : I> : I { U u; int f() { return u.f() + 1; } }";

/// Makes a program with a construct that comes `n` times.
type Make = fn(usize) -> String;

/// Things that lie in each other. Everyone who walks over them goes down with them, so there is a limit.
const NESTED: &[(&str, Make)] = &[
    // Each of these takes several levels.
    ("lambdas", |n| {
        program(
            "",
            &format!("x = {};", nest(n / 7, "((int a) => a + ", "x", ")(1)")),
        )
    }),
    ("blocks of lambdas", |n| {
        program(
            "",
            &format!(
                "let f = {};",
                nest(n / 9, "(int a) => { let g = ", "x", "; return a; }")
            ),
        )
    }),
    ("lambdas that give lambdas", |n| {
        program("", &format!("let f = {};", nest(n / 4, "() => ", "x", "")))
    }),
    ("parentheses", |n| {
        program("", &format!("x = {};", nest(n, "(", "x", ")")))
    }),
    ("signs", |n| {
        program("", &format!("x = {};", nest(n, "- ", "x", "")))
    }),
    ("casts", |n| {
        program("", &format!("x = {};", nest(n, "(int)", "x", "")))
    }),
    ("calls", |n| {
        program(
            "T f<T>(T x) { return x; }",
            &format!("x = {};", nest(n, "f(", "x", ")")),
        )
    }),
    ("sums to the right", |n| {
        program("", &format!("x = {};", nest(n, "x + (", "x", ")")))
    }),
    ("choices", |n| {
        program("", &format!("x = {};", nest(n, "b ? 1 : ", "x", "")))
    }),
    ("assignments", |n| {
        program("", &format!("x = {};", nest(n, "x = ", "1", "")))
    }),
    ("elements", |n| {
        program(
            "",
            &format!("int a[2] = {{ 0, 1 }}; x = {};", nest(n, "a[", "0", "]")),
        )
    }),
    ("lists", |n| {
        program(
            "",
            &format!("int a[1] = {}; x = a[0];", nest(n, "{", "1", "}")),
        )
    }),
    ("swizzles", |n| {
        program("", &format!("float2 v = y; y = v{}.x;", ".yx".repeat(n)))
    }),
    ("methods", |n| {
        program(
            "struct S { int v; S next() { S s = { v + 1 }; return s; } }",
            &format!("S s = {{ x }}; x = s{}.v;", ".next()".repeat(n)),
        )
    }),
    ("blocks", |n| program("", &nest(n, "{", "x++;", "}"))),
    ("conditions", |n| {
        program("", &nest(n, "if (x > 1) ", "x++;", ""))
    }),
    ("alternatives", |n| {
        let more = repeat(n, |i| format!("else if (x == {i}) x += 2;\n"));
        program("", &format!("if (b) x++;\n{more}"))
    }),
    ("loops", |n| {
        program("", &nest(n, "while (x > 1) ", "x--;", ""))
    }),
    ("arrays of arrays", |n| {
        let types = repeat(n, |i| format!("typedef A{i} A{}[1];\n", i + 1));
        program(
            &format!("typedef int A0;\n{types}"),
            &format!("A{n} a; x = sizeof(a);"),
        )
    }),
    ("generic arguments", |n| {
        program(
            "struct Tagged<T> { int k; }",
            &format!("{} t; t.k = x; x = t.k;", nest(n, "Tagged<", "int", ">")),
        )
    }),
    ("aliases of generic types", |n| {
        let types = repeat(n, |i| format!("typedef Tagged<A{i}> A{};\n", i + 1));
        program(
            &format!("struct Tagged<T> {{ int k; }}\ntypedef int A0;\n{types}"),
            &format!("A{n} t; t.k = x; x = t.k;"),
        )
    }),
    ("types with constraints in a parameter", |n| {
        let (written, of) = (nest(n, "W<", "T", ">"), nest(n, "W<", "S", ">"));
        program(
            &format!("{WRAPPED}\nint take<T : I>({written} p) {{ return p.f(); }}"),
            &format!("{of} s = {{}}; x = take(s);"),
        )
    }),
    ("types with constraints in the elements of a pack", |n| {
        let (written, of) = (nest(n, "W<", "each T", ">"), nest(n, "W<", "S", ">"));
        program(
            &format!(
                "{WRAPPED}\nint take<each T : I>(expand {written} p) {{ int s = 0; expand s += (each p).f(); return s; }}"
            ),
            &format!("{of} s = {{}}; x = take(s, s);"),
        )
    }),
    ("types with constraints that an extension extends", |n| {
        let aliases = repeat(n, |i| format!("typealias A{} = W<A{i}>;\n", i + 1));
        program(
            &format!(
                "{WRAPPED}\ntypealias A0 = S;\n{aliases}extension A{n} : J {{ int j() {{ return f(); }} }}
                int g<T : J>(T t) {{ return t.j(); }}"
            ),
            &format!("A{n} s = {{}}; x = g(s);"),
        )
    }),
    ("structs", |n| {
        let types = repeat(n, |i| format!("struct S{} {{ S{i} s; int k; }}\n", i + 1));
        program(
            &format!("struct S0 {{ int k; }}\n{types}"),
            &format!("S{n} s; s.k = x; x = s.k;"),
        )
    }),
    ("interfaces", |n| {
        let types = repeat(n, |i| format!("interface I{} : I{i} {{ }}\n", i + 1));
        program(
            &format!(
                "interface I0 {{ int g(); }}\n{types}\nstruct S : I{n} {{ int g() {{ return 1; }} }}
int f<T : I{n}>(T t) {{ return t.g(); }}"
            ),
            "S s; x = f(s);",
        )
    }),
    ("structs that inherit from each other", |n| {
        let types = repeat(n, |i| format!("struct S{} : S{i} {{ }}\n", i + 1));
        program(
            &format!("#pragma warning(disable: 30816)\nstruct S0 {{ int k; }}\n{types}"),
            &format!("S{n} s; s.k = x; x = s.k;"),
        )
    }),
    ("macro calls", |n| {
        program(
            "#define F(a) (a)",
            &format!("x = {};", nest(n, "F(", "x", ")")),
        )
    }),
    ("methods of an interface", |n| {
        program(
            SHAPES,
            &format!("IShape s = shape(x); x = s{}.area();", ".next()".repeat(n)),
        )
    }),
    ("values of an interface", |n| {
        let types = repeat(n, |i| {
            format!(
                "struct S{} : IShape {{ S{i} s; int area() {{ return s.area(); }} IShape next() {{ return this; }} }}\n",
                i + 1
            )
        });
        program(
            &format!("{SHAPES}\ntypedef Square S0;\n{types}"),
            &format!("IShape s = shape(x); S{n} t; if (b) s = t; x = s.area();"),
        )
    }),
];

/// Things that stand beside each other, or lead from one to the next.
const LONG: &[(&str, Make)] = &[
    ("sums", |n| {
        program("", &format!("y = y{};", " + y * 2.0 - 1".repeat(n)))
    }),
    ("conjunctions", |n| {
        program("", &format!("if (b{}) x = 2;", " && x > 1".repeat(n)))
    }),
    ("commas", |n| {
        program("", &format!("x = (x{});", ", x".repeat(n)))
    }),
    ("operators of a struct", |n| {
        program(
            "struct S { int v; }\nS operator+(S a, S b) { S r = { a.v + b.v }; return r; }",
            &format!("S s = {{ x }}; x = (s{}).v;", " + s".repeat(n)),
        )
    }),
    ("operators of a constraint", |n| {
        program(
            &format!(
                "T f<T : IArithmetic>(T a) {{ return a{}; }}",
                " + a".repeat(n)
            ),
            "x = f(x);",
        )
    }),
    ("lengths", |n| {
        program(
            &format!(
                "int f<let N : int>() {{ int a[N{}]; a[0] = 1; return a[0]; }}",
                " + 1".repeat(n)
            ),
            "x = f<1>();",
        )
    }),
    ("constants", |n| {
        let more = repeat(n, |i| format!("static const int c{i} = c{} + 1;\n", i + 1));
        program(&format!("{more}static const int c{n} = 1;"), "x = c0;")
    }),
    ("aliases", |n| {
        let more = repeat(n, |i| format!("typealias A{i} = A{};\n", i + 1));
        program(&format!("{more}typealias A{n} = int;"), "A0 a = 1; x = a;")
    }),
    ("functions", |n| {
        let more = repeat(n, |i| {
            format!(
                "func f{i}(int x) -> int {{ let r = f{}(x); return r; }}\n",
                i + 1
            )
        });
        program(
            &format!("{more}int f{n}(int x) {{ return x; }}"),
            "x = f0(x);",
        )
    }),
    ("statements", |n| {
        program("", &repeat(n, |i| format!("if (x == {i}) y += 1;\n")))
    }),
    ("calls of an interface", |n| {
        program(
            SHAPES,
            &format!(
                "IShape s = shape(x); x = s.area(){};",
                " + s.area()".repeat(n)
            ),
        )
    }),
    ("operators of an interface", |n| {
        program(
            &format!(
                "{SHAPES}\nIShape operator+(IShape a, IShape b) {{ if (a.area() > 1) return a; return b; }}"
            ),
            &format!("IShape s = shape(x); x = (s{}).area();", " + s".repeat(n)),
        )
    }),
    ("combined interfaces", |n| {
        let interfaces = repeat(n, |i| format!("interface I{i} {{ int g{i}(); }}\n"));
        let members = repeat(n, |i| format!("int g{i}() {{ return {i}; }}\n"));
        let all = repeat(n - 1, |i| format!("I{i} & ")) + &format!("I{}", n - 1);
        program(
            &format!(
                "{interfaces}struct S : {all} {{ {members} }}\nint f<T : {all}>(T t) {{ return t.g0(); }}"
            ),
            "S s; x = f(s);",
        )
    }),
    ("extensions of all types", |n| {
        program(&general_extensions(n), "S s = {}; x = f(s);")
    }),
    ("aliases that an extension extends", |n| {
        let aliases = repeat(n, |i| format!("typealias A{} = A{i};\n", i + 1));
        program(
            &format!(
                "{WRAPPED}\ntypealias A0 = S;\n{aliases}extension A{n} : J {{ int j() {{ return f(); }} }}
                int g<T : J>(T t) {{ return t.j(); }}"
            ),
            "S s = {}; x = g(s);",
        )
    }),
    ("macros that name the one before", |n| {
        let more = repeat(n, |i| format!("#define A{} A{i} + 1\n", i + 1));
        program(&format!("#define A0 x\n{more}"), &format!("x = A{n};"))
    }),
    ("lambdas", |n| {
        program(
            "",
            &repeat(n, |i| {
                format!("let f{i} = (int a) => a + x; y += f{i}({i});\n")
            }),
        )
    }),
    ("arguments of a pack", |n| {
        program(
            "int sum<each T>(expand each T t) where T == int { int s = 0; expand s += each t; return s; }",
            &format!("x = sum(x{});", ", x".repeat(n)),
        )
    }),
    ("cases", |n| {
        let more = repeat(n, |i| format!("case {i}: y += 1; break;\n"));
        program("", &format!("switch (x) {{ {more} default: break; }}"))
    }),
    ("defaults of generic parameters", |n| {
        let types = repeat(n, |i| {
            format!("struct S{i}<T : I = A, let N : int = {i}> {{ T t; int a[N + 1]; }}\n")
        });
        program(
            &format!("interface I {{ }}\nstruct A : I {{ int v; }}\n{types}"),
            &repeat(n, |i| format!("S{i}<> s{i} = {{ }}; x += s{i}.t.v;\n")),
        )
    }),
    ("values beside a constructor of an extension", |n| {
        program(
            "struct S { int a; int b; }
            extension S { __init(int2 v) { a = v.x; b = v.y; } }",
            &repeat(n, |i| format!("S s{i} = {{ x, {i} }}; x = s{i}.b;\n")),
        )
    }),
    ("the derivative of statements", |n| {
        both_derivatives("", &"x = x * x + 1;\n".repeat(n))
    }),
    ("the derivative of branches", |n| {
        both_derivatives("", &repeat(n, |i| format!("if (x > {i}) x = x * x;\n")))
    }),
    ("the derivative of calls through an interface", |n| {
        both_derivatives(
            "interface I : IDifferentiable { [Differentiable] float of(float x); }
            struct A : I { float a; [Differentiable] float of(float x) { return a * x; } }
            struct B : I { float a; float b; [Differentiable] float of(float x) { return b * x; } }",
            &format!(
                "I i = A(x); if (x > 2) i = B(x, 1);\n{}",
                "x = i.of(x);\n".repeat(n)
            ),
        )
    }),
];

#[test]
fn ordinary_depths_and_lengths_work() {
    on_a_small_stack(|| {
        for (name, source) in NESTED.iter().chain(LONG) {
            let answer = compile(&source(60));
            assert_eq!(answer.status, Status::Ok, "{name}: {}", pages(&answer));
        }
    });
}

#[test]
fn too_deep_nesting_is_an_error() {
    on_a_small_stack(|| {
        for (name, source) in NESTED {
            let answer = compile(&source(5000));
            assert_eq!(answer.status, Status::Failed, "{name}");
            let codes = codes(&answer);
            let limits = ["S0100", "E39997"];
            assert!(limits.contains(&codes[0]), "{name}: {codes:?}");
            assert!(codes.len() < 4, "{name}: {codes:?}");
        }
    });
}

/// What is just not too deep needs the most of the stack, and where that is differs from program to program.
#[test]
fn the_deepest_programs_fit_on_the_stack() {
    on_a_small_stack(|| {
        for (name, source) in NESTED {
            for n in [90, 120, 150, 180, 195] {
                let answer = compile(&source(n));
                // Notes have no code of their own.
                let is_a_limit = |c: &str| ["", "S0100", "E39997", "E55204"].contains(&c);
                assert!(
                    answer.status == Status::Ok || codes(&answer).iter().all(|c| is_a_limit(c)),
                    "{name} {n}: {}",
                    pages(&answer)
                );
            }
        }
    });
}

/// Each wrong name is an error, but only the first ones of a body are compared with everything that has a name.
#[test]
fn thousands_of_wrong_names_are_answered_quickly() {
    let names = |of: &str| repeat(4000, |i| of.replace('#', &i.to_string()));
    let right = names("int value# = 0;\n");
    let answer = compile(&program("", &(right + &names("x = valve#;\n"))));
    let helped = answer.messages.iter().filter(|m| !m.help.is_empty());
    assert_eq!((codes(&answer).len(), helped.count()), (4000, 100));
}

/// Nobody follows the ways through such a function, but a mistake that stands there is one all the same.
#[test]
fn mistakes_in_very_large_functions_are_reported() {
    on_a_small_stack(|| {
        let many = repeat(600, |n| {
            format!("int v{n} = 0; if (x > {n}) v{n} = x; y += v{n};\n")
        });
        let source = program(
            "",
            &format!("int list[2] = {{ x, 1 }};\n{many}\nx %= 0; x += list[2];"),
        );
        let answer = compile(&source);
        assert_eq!(codes(&answer), ["E30002", "E30029"]);
    });
}

/// Nobody knows which members the bases have that were not looked at, so a missing one is no second mistake.
#[test]
fn too_many_levels_are_one_error() {
    on_a_small_stack(|| {
        for (chain, most) in [
            ("structs that inherit from each other", 127),
            ("structs", 127),
            ("interfaces", 95),
        ] {
            let (_, source) = NESTED.iter().find(|c| c.0 == chain).unwrap();
            let answer = compile(&source(most));
            assert_eq!(answer.status, Status::Ok, "{chain}: {}", pages(&answer));
            for n in [most + 1, most + 2, 129, 200, 1000] {
                let answer = compile(&source(n));
                assert_eq!(codes(&answer), ["E39997"], "{chain}: {}", pages(&answer));
            }
        }
    });
}

/// What counts is how the types lie in each other, and not which of them is looked at first.
#[test]
fn levels_are_counted_in_any_order() {
    let chain = repeat(127, |i| format!("struct S{} : S{i} {{ }}\n", i + 1));
    let chain = format!("#pragma warning(disable: 30816)\nstruct S0 {{ int k; }}\n{chain}");
    let wrong = move |before: &str, after: &str| {
        let answer = compile(&program(&format!("{before}\n{chain}\n{after}"), ""));
        match answer.status {
            Status::Ok => Vec::new(),
            _ => codes(&answer).iter().map(|c| c.to_string()).collect(),
        }
    };
    on_a_small_stack(move || {
        assert!(wrong("uniform int before;", "").is_empty());
        assert!(wrong("", "uniform S127 all;").is_empty());
        assert!(wrong("", "struct Around { S126 s; }").is_empty());
        let around = "struct Around { S127 s; }";
        assert_eq!(wrong("", around), ["E39997"]);
        assert_eq!(wrong(around, ""), ["E39997"]);
        assert_eq!(wrong("struct Around { S127 s[2]; }", ""), ["E39997"]);
    });
}

/// Each struct contains the one before it twice, so the last one has more parts than anyone could look at one by one.
#[test]
fn structs_that_contain_others_twice_are_looked_at_once() {
    const USES: &[(&str, Make)] = &[
        ("a variable", |n| program("", &format!("S{n} s; s = s;"))),
        ("an initial value", |n| {
            program("", &format!("S{n} s = {{ }}; s = s;"))
        }),
        ("a parameter", |n| {
            program(
                &format!("uniform S{n} s;\nint f(S{n} s) {{ return 1; }}"),
                "x = f(s);",
            )
        }),
        ("a buffer", |n| {
            program(
                &format!("RWStructuredBuffer<S{n}> s;\nint f(S{n} s) {{ return 1; }}"),
                "x = f(s[0]);",
            )
        }),
        ("a generic function", |n| {
            program(
                "int f<T>(T t) { Optional<T> o = t; return o.hasValue ? 1 : 2; }",
                &format!("S{n} s; x = f(s);"),
            )
        }),
        ("a value of an interface", |n| {
            program(
                &format!(
                    "struct S : IShape {{ S{n} s; int area() {{ return 1; }} IShape next() {{ return this; }} }}"
                ),
                "S t; IShape s = shape(x); if (b) s = t; x = s.area();",
            )
        }),
    ];
    on_a_small_stack(|| {
        for inside in ["", "int v;", "int v = 1;", "Texture2D v;", "IShape v;"] {
            for (name, make) in USES {
                let types = repeat(50, |i| format!("struct S{} {{ S{i} a; S{i} b; }}\n", i + 1));
                let source = make(50);
                let answer = compile(&format!(
                    "{SHAPES}\nstruct S0 {{ {inside} }}\n{types}{source}"
                ));
                // Nothing is an empty value of a texture, and some programs read the struct before it is set.
                // A value of an interface cannot hold a texture.
                let known = ["S0001", "E30521", "E39999", "E41003", "E41014", "E41016"];
                let codes = codes(&answer);
                assert!(
                    codes.iter().all(|c| known.contains(c)),
                    "{name}, {inside}: {codes:?}"
                );
            }
        }
    });
}

/// Each name stands for a type that contains the one before it twice, and nobody knows what `T` and `U` are.
#[test]
fn records_that_contain_others_twice_are_looked_at_once() {
    let said = |first: &str| {
        let records = repeat(50, |i| format!("struct S{} {{ S{i} a; S{i} b; }}\n", i + 1));
        let source = format!(
            "import experimental.workgraph;\nstruct S0 {{ {first} }}\n{records}
[shader(\"node\")] [NodeLaunch(\"broadcasting\")] [NodeMaxDispatchGrid(2, 1, 1)] [numthreads(1, 1, 1)]
void main(DispatchNodeInputRecord<S50> i, [MaxRecords(1)] NodeOutput<S50> o) {{}}"
        );
        let mut request = common::request("test.slang");
        request.complete = true;
        request.experimental = true;
        let platform = Platform {
            version: (6, 8),
            ..Platform::new(Lang::Hlsl)
        };
        request
            .targets
            .push(Target::Code(CodeTarget::new(platform)));
        let answer = common::session(&[("test.slang", source)]).compile(&request);
        pages(&answer)
    };
    on_a_small_stack(move || {
        for (first, what) in [
            (
                "uint v;",
                "no record says how many groups the node 'main' starts",
            ),
            (
                "uint3 v : SV_DispatchGrid;",
                "say several times how many groups they start",
            ),
            ("", "have nothing in them"),
            ("RWBuffer<uint> v;", "are no struct of numbers"),
        ] {
            let pages = said(first);
            assert!(pages.contains(what), "{first}: {pages}");
        }
    });
}

#[test]
fn unknown_types_that_contain_others_twice_are_looked_at_once() {
    on_a_small_stack(|| {
        for first in [
            "Two<T, int>",
            "Tuple<expand each U>",
            "Two<__packBranch(U, int, float), int>",
            "functype(T) -> T",
            "Shape<__shapeSwap(D, 0, 1)>",
            "Shape<__shapeSwap(D, N, 1)>",
        ] {
            let names = repeat(50, |i| format!("typealias A{} = Two<A{i}, A{i}>;\n", i + 1));
            let answer = compile(&program(
                &format!(
                    "struct Two<A, B> {{ int x; }}
                    struct Shape<let each D : int> {{ int x; }}
                    int use<T>(Two<T, T> p) {{ return p.x; }}
                    int f<let N : int, T, each U, let each D : int>(T t, expand each U u, Shape<D> s)
                    {{
                        typealias A0 = {first};
                        {names}
                        Two<A50, A50> p = {{ 1 }};
                        return use(p);
                    }}"
                ),
                "Shape<2, 3> s; x = f<0>(x, 1, 2.0, s);",
            ));
            assert_eq!(answer.status, Status::Ok, "{first}: {}", pages(&answer));
        }
    });
}

/// The names in what an extension extends are read before anything is known about its type.
#[test]
fn extended_types_that_contain_others_twice_are_looked_at_once() {
    on_a_small_stack(|| {
        for bound in ["", " : I"] {
            let names = repeat(50, |i| format!("typealias A{} = Two<A{i}, A{i}>;\n", i + 1));
            let answer = compile(&program(
                &format!(
                    "{WRAPPED}
                    struct Two<A{bound}, B{bound}> {{ int v; }}
                    extension<A{bound}, B{bound}> Two<A, B> : I {{ int f() {{ return v; }} }}
                    typealias A0 = S;
                    {names}
                    extension A50 : J {{ int j() {{ return f() + 1; }} }}
                    int both<T{bound}>(Two<T, T> p) {{ return p.v; }}
                    int g<T : J>(T t) {{ return t.j(); }}"
                ),
                "A50 p = { 1 }; x = g(p) + both(p);",
            ));
            assert_eq!(answer.status, Status::Ok, "{bound}: {}", pages(&answer));
        }
    });
}

/// An extension for all types makes a program ask which claims count, and that asks about the type of each argument.
#[test]
fn arguments_that_contain_others_twice_are_looked_at_once() {
    on_a_small_stack(|| {
        let names = repeat(50, |i| format!("typealias A{} = Two<A{i}, A{i}>;\n", i + 1));
        let answer = compile(&program(
            &format!(
                "{WRAPPED}
                struct Two<A : I, B : I> : I {{ int v; int f() {{ return v; }} }}
                extension<T : I> T : J {{ int j() {{ return f() + 1; }} }}
                typealias A0 = S;
                {names}
                int g<T : J>(T t) {{ return t.j(); }}"
            ),
            "A50 p = { 1 }; x = g(p);",
        ));
        assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
    });
}

/// What is in a value of an interface stays open in the types around it until the code for it is chosen.
#[test]
fn open_types_that_contain_others_twice_are_looked_at_once() {
    on_a_small_stack(|| {
        for (bound, is_known) in [("", false), (" : IShape", true)] {
            let steps = repeat(50, |i| format!("let a{} = twice(a{i});\n", i + 1));
            let answer = compile(&program(
                &format!(
                    "{SHAPES}
                    struct Two<A{bound}, B{bound}> : IShape
                    {{
                        int v;
                        int area() {{ return v; }}
                        IShape next() {{ return shape(v); }}
                    }}
                    Two<T, T> twice<T{bound}>(T t) {{ return {{ 1 }}; }}"
                ),
                &format!("IShape a0 = shape(x);\n{steps} x = a50.v;"),
            ));
            // Without a constraint nobody can choose the code for the function.
            assert_eq!(answer.status == Status::Ok, is_known, "{}", pages(&answer));
            assert_eq!(
                codes(&answer).contains(&"E33180"),
                !is_known,
                "{}",
                pages(&answer)
            );
        }
    });
}

#[test]
fn constraints_that_build_on_each_other_are_read_once() {
    on_a_small_stack(|| {
        let way = ".A".repeat(20);
        for bound in ["I", "I, J", "K"] {
            // Each constraint asks what is known about the types before it.
            let wheres = repeat(20, |k| format!(" where T{} : {bound}", ".A".repeat(k + 1)));
            let answer = compile(&program(
                &format!(
                    "interface I {{ associatedtype A : I; int v(); }}
                    interface J : I {{}}
                    interface K : J {{}}
                    struct End : K {{ typealias A = End; int n; int v() {{ return n; }} }}
                    int same<T : I>(T{way} x) {{ return x.v(); }}
                    int f<T : I>(T{way} x){wheres} {{ return same<T>(x); }}"
                ),
                "End e = { 1 }; x = f<End>(e);",
            ));
            assert_eq!(answer.status, Status::Ok, "{bound}: {}", pages(&answer));
        }
    });
}

#[test]
fn equations_between_types_are_followed_once() {
    on_a_small_stack(|| {
        let params = repeat(100, |k| format!("T{k} : I, ")) + "U : I";
        let ring = |member: &str| {
            let one = |k| format!(" where T{k}{member} == T{}", (k + 1) % 100);
            repeat(100, one)
        };
        // Each level holds the one below it twice.
        let levels = "struct Pair<A, B> { A a; B b; }\ntypealias L0<T> = T;".to_string()
            + &repeat(60, |k| {
                format!(" typealias L{}<T> = Pair<L{k}<T>, L{k}<T>>;", k + 1)
            });
        for (more, function) in [
            // What each one says is about a type that only the one before makes known.
            (
                String::new(),
                format!(
                    "int f<{params}>(T99.A.B x){} {{ return x; }}",
                    repeat(100, |k| format!(" where T{k}.A.B == int"))
                ),
            ),
            (
                String::new(),
                format!(
                    "int f<{params}>(T0.A.A.A.B x) where T3.B == int{} {{ return x; }}",
                    ring(".A")
                ),
            ),
            (
                String::new(),
                format!(
                    "int f<{params}>(T0.A.B x) where T99.A.B == int{} {{ return x; }}",
                    ring("")
                ),
            ),
            // The names that the interface speaks about have no end.
            (
                "interface J : I { associatedtype Next : J; __constraint Next.B == B; __constraint Next.A == A; }"
                    .to_string(),
                "int f<T : J, U : J>(U.B x) where U.A == T.Next.Next.A where T.B == int where T.Next.Next == U.Next { return x; }"
                    .to_string(),
            ),
            (
                levels.clone(),
                "int f<T : I, U : I>(U.B x) where T.B == int where L60<T.B> == L60<U.B> { return x; }"
                    .to_string(),
            ),
            (
                levels
                    + " interface J { associatedtype C : I; associatedtype D; __constraint D == L60<C.B>; }",
                "int f<T : J>(T.D x) where T.C.B == int { L60<int> y = x; return 1; }".to_string(),
            ),
        ] {
            let answer = compile(&program(
                &format!("interface I {{ associatedtype A : I; associatedtype B; }}\n{more}\n{function}"),
                "x = 1;",
            ));
            assert_eq!(answer.status, Status::Ok, "{function}: {}", pages(&answer));
        }
    });
}

/// Each constraint needs what another one says, so that all of them lie in each other when they are read.
#[test]
fn constraints_that_need_each_other_can_have_any_order() {
    let compile = |lines: &[String]| {
        let lines = lines.concat();
        compile(&program(
            &format!(
                "interface IContext {{ }}
                interface IStage<T, U> where T : IContext where U : IContext
                {{
                    associatedtype Out : IContext;
                    associatedtype More : IContext;
                }}
                interface ILayout {{ {lines} }}
                int f<L : ILayout>(L layout) {{ return 1; }}"
            ),
            "",
        ))
    };
    let stage = |i, from| format!("associatedtype A{i} : IStage<A{from}.Out, A{from}.More>;\n");
    on_a_small_stack(move || {
        for n in [2, 1000] {
            let mut lines = vec![
                "associatedtype Start : IContext;\n".to_string(),
                "associatedtype A0 : IStage<Start, Start>;\n".to_string(),
            ];
            lines.extend((1..n).map(|i| stage(i, i - 1)));
            for order in ["forwards", "backwards"] {
                let answer = compile(&lines);
                let status = answer.status;
                assert_eq!(status, Status::Ok, "{n} {order}: {}", pages(&answer));
                lines.reverse();
            }
            // Nothing says what the first one is when it needs the last one.
            let circle: Vec<_> = (0..n).map(|i| stage(i, (i + 1) % n)).collect();
            assert_eq!(codes(&compile(&circle)), vec!["E30027"; 2 * n]);
        }
    });
}

/// The interfaces for rays need each other too. Wherever a chain of names in front of them ends, they are read together.
#[test]
fn constraints_that_need_each_other_can_come_after_any_number_of_names() {
    on_a_small_stack(|| {
        for n in (0..200).step_by(5) {
            let names = repeat(n, |i| format!("typedef A{} A{i};\n", i + 1));
            let source = format!(
                "import slang.raytracing.portable;
                {names} typedef rt::ClosestHitInput<Hit> A{n};
                struct Trace : rt::ITraceContext
                {{
                    typealias AccelerationStructure = rt::AccelerationStructure;
                    typealias Motion = rt::NoMotion;
                }}
                struct Hit : rt::IHitContext
                {{
                    typealias TraceContext = Trace;
                    typealias Payload = void;
                    typealias Primitive = rt::BoundingBoxPrimitive<float2>;
                    typealias Record = void;
                }}
                int uses(A0 x) {{ return 1; }}"
            );
            let mut request = common::request("test.slang");
            request.experimental = true;
            request.complete = true;
            let answer = common::session(&[("test.slang", source)]).compile(&request);
            assert_eq!(answer.status, Status::Ok, "{n}: {}", pages(&answer));
        }
    });
}

/// A way that leads back to its start is noticed after any number of steps.
#[test]
fn circles_of_any_length_are_one_error() {
    type One = fn(usize, usize) -> String;
    const CIRCLES: &[(&str, One)] = &[
        ("E40002", |i, next| format!("typealias A{i} = A{next};\n")),
        ("E40002", |i, next| {
            format!("static const let c{i} = c{next};\n")
        }),
        ("E39999", |i, next| {
            format!("static const int c{i} = c{next} + 1;\n")
        }),
        ("E39999", |i, next| {
            format!("static const int c{i} = sizeof(int[c{next}]);\n")
        }),
        ("E39999", |i, next| {
            format!("struct S{i} {{ static const int c = S{next}::c; }}\n")
        }),
        ("E39999", |i, next| {
            format!("interface I{i} : I{next} {{ int f{i}(); }}\n")
        }),
        ("E41001", |i, next| {
            format!("struct S{i} {{ S{next} next; }}\n")
        }),
    ];
    on_a_small_stack(|| {
        for (code, one) in CIRCLES {
            for n in [2, 50, 100] {
                let source = program(&repeat(n, |i| one(i, (i + 1) % n)), "");
                let answer = compile(&source);
                assert_eq!(codes(&answer), [*code], "{n}: {}", one(0, 1));
            }
        }
    });
}

/// Every call needs a new copy of the function, for a type or number that has not been there before.
#[test]
fn generic_code_that_always_needs_more_of_itself_is_an_error() {
    on_a_small_stack(|| {
        for (function, call) in [
            (
                "int f<T>(T v, int n) { T a[2] = { v, v }; return n == 0 ? 0 : f(a, n - 1); }",
                "x = f(1, x);",
            ),
            (
                "int f<let N : int>(int n) { return n == 0 ? 0 : f<N + 1>(n - 1); }",
                "x = f<0>(x);",
            ),
            (
                "struct Link<T> { Link<T*>* next; int k; }\nuniform Link<int>* list;",
                "x = list.k;",
            ),
            // The type of `v` is in itself on more and more ways.
            (
                "int f<T>(T v, int n) { return n == 0 ? 0 : f(makeTuple(v, v), n - 1); }",
                "x = f(1, x);",
            ),
            (
                "int f<T>(functype(int) -> int g, T v, int n) { return n == 0 ? 0 : f(g, makeTuple(v, v), n - 1); }",
                "x = f((int a) => a, 1, x);",
            ),
            (
                "int f<each T>(int n, expand each T v) { return n == 0 ? 0 : f(n - 1, 1, expand each v); }",
                "x = f(x);",
            ),
            // No value has any of these types. Only the calls grow.
            (
                "interface IMake { static int make(); }
                struct End : IMake { static int make() { return 1; } }
                struct Pair<T : IMake> : IMake { static int make() { return T.make() + 1; } }
                int f<T : IMake>(int n) { return n == 0 ? T.make() : f<Pair<T>>(n - 1); }",
                "x = f<End>(x);",
            ),
        ] {
            let answer = compile(&program(function, call));
            let codes = codes(&answer);
            assert!(!codes.is_empty(), "{function}");
            assert!(
                codes.iter().all(|c| *c == "E55207"),
                "{function}: {codes:?}"
            );
        }
    });
}

/// Each body stands in the place of two calls in the next one, so there are more copies than anyone could look at one by one.
#[test]
fn bodies_inside_of_bodies_are_looked_at_once() {
    let source = |n: usize| {
        let more = repeat(n, |i| {
            format!(
                "[__unsafeForceInlineEarly] float g{}(float x) {{ return g{i}(x) * g{i}(x + 1); }}\n",
                i + 1
            )
        });
        let first = "float cut(float x) { return x; }
            [__unsafeForceInlineEarly] float g0(float x) { return cut(x) * x; }\n";
        both_derivatives(&format!("{first}{more}"), &format!("x = g{n}(x);"))
    };
    on_a_small_stack(move || {
        for n in [3, 30] {
            let answer = compile(&source(n));
            assert_eq!(codes(&answer), ["E41022"], "{}", pages(&answer));
        }
        for n in [40, 1000] {
            let answer = compile(&source(n));
            assert_eq!(codes(&answer), ["S0001"], "{}", pages(&answer));
        }
    });
}

#[test]
fn derivatives_that_grow_without_end_are_refused() {
    // Each derivative of a derivative is several times as large as the one before.
    let repeated = |n: usize| {
        let more = repeat(n, |i| {
            format!(
                "[Differentiable] float g{}(float x) {{ return fwd_diff(g{i})(diffPair(x, 1)).d; }}\n",
                i + 1
            )
        });
        let first = "[Differentiable] float g0(float x) { return sin(x) * x; }\n";
        both_derivatives(&format!("{first}{more}"), &format!("x = g{n}(x);"))
    };
    // What each function keeps for the way back holds twice what the next one keeps.
    let doubled = |n: usize| {
        let more = repeat(n, |i| {
            format!(
                "[Differentiable] float g{}(float x) {{ return g{i}(x) * g{i}(x + 1); }}\n",
                i + 1
            )
        });
        let first = "[Differentiable] float g0(float x) { return x * x; }\n";
        both_derivatives(&format!("{first}{more}"), &format!("x = g{n}(x);"))
    };
    // The same without the doubling, where only the running program knows which function is called.
    let hidden = |n: usize| {
        let more = repeat(n, |i| {
            let k = i + 1;
            format!(
                "interface I{k} {{ [Differentiable] float of(float x); }}
                struct A{k} : I{k} {{ [Differentiable] float of(float x) {{ I{i} i = A{i}(); if (x > 1) i = B{i}(); return i.of(x) * x; }} }}
                struct B{k} : I{k} {{ [Differentiable] float of(float x) {{ I{i} i = B{i}(); if (x > 2) i = A{i}(); return i.of(x) + x; }} }}
                "
            )
        });
        let first = "interface I0 { [Differentiable] float of(float x); }
            struct A0 : I0 { [Differentiable] float of(float x) { return x * x; } }
            struct B0 : I0 { [Differentiable] float of(float x) { return x * 3; } }\n";
        both_derivatives(
            &format!("{first}{more}"),
            &format!("I{n} i = A{n}(); if (x > 3) i = B{n}(); x = i.of(x);"),
        )
    };
    // What follows a way out lies inside of a branch, one in the other.
    let left = |n: usize| {
        let ways = repeat(n * 10, |i| {
            format!("if (x > {i}) return x * x;\n x += 1;\n")
        });
        both_derivatives("", &ways)
    };
    on_a_small_stack(move || {
        for make in [
            &repeated as &dyn Fn(usize) -> String,
            &doubled,
            &hidden,
            &left,
        ] {
            let answer = compile(&make(3));
            assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
            for n in [24, 100] {
                let answer = compile(&make(n));
                if answer.status != Status::Ok {
                    let pages = pages(&answer);
                    assert!(["S0001", "S0100"].contains(&codes(&answer)[0]), "{pages}");
                    // The place is in the program, whatever has been looked at in the library.
                    assert!(pages.contains("--> test.slang"), "{pages}");
                }
            }
        }
    });
}
