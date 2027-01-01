//! What a host sees of a session: which sources it asks for, when it stops, and what it says about several files.

mod common;

use common::*;
use slag::base::List;
use slag::ir::{Lang, Platform, Rules};
use slag::{CodeTarget, ModuleRequest, Need, Session, Status, Target, WarningRules};

const MAIN: &str = r#"
import shapes.round;
import my_colors;
void main() { printf("%d %d\n", area(2), red()); }
"#;
const ROUND: &str = "public int area(int r) { return 3 * r * r; }";
const COLORS: &str = "public int red() { return 255; }";

#[test]
fn missing_sources_are_asked_for_together() {
    let mut s = Session::new();
    let request = request_to_run("src/main.slang");
    let a = s.compile(&request);
    assert_eq!(a.status, Status::NeedSource);
    assert_eq!(a.missing.len(), 1);
    assert_eq!(a.missing[0].need, Need::Main);

    s.provide("src/main.slang", "", MAIN);
    let a = s.compile(&request);
    assert_eq!(a.status, Status::NeedSource);
    let asked: Vec<(&str, &str, Vec<&str>)> = a
        .missing
        .iter()
        .map(|m| {
            let names = m.candidates.iter().map(|c| c.as_str()).collect();
            (m.written.as_str(), m.from.as_str(), names)
        })
        .collect();
    assert_eq!(
        asked,
        [
            (
                "shapes/round",
                "src/main.slang",
                vec!["src/shapes/round.slang", "src/shapes/round.slang.md"]
            ),
            (
                "my_colors",
                "src/main.slang",
                vec![
                    "src/my_colors.slang",
                    "src/my-colors.slang",
                    "src/my_colors.slang.md",
                    "src/my-colors.slang.md"
                ]
            ),
        ]
    );
    assert!(a.messages.is_empty());

    s.provide("src/shapes/round.slang", "", ROUND);
    s.provide_absent("src/my_colors.slang");
    s.provide("src/my-colors.slang", "", COLORS);
    let a = s.compile(&request);
    assert_eq!(run(&a), "12 255\n");
    let files: Vec<&str> = a.files.iter().map(|f| f.as_str()).collect();
    assert_eq!(
        files,
        [
            "src/main.slang",
            "src/shapes/round.slang",
            "src/my-colors.slang"
        ]
    );
}

/// The first path of everything that a session asks for, and whether it is only a guess.
fn asked(a: &slag::Answer) -> Vec<(&str, bool)> {
    let first = |m: &slag::Missing| m.candidates[0].as_str().to_string();
    let all = a.missing.iter();
    all.map(|m| (first(m).leak() as &str, m.is_guess)).collect()
}

/// A program in which one file decides whether others are needed.
const LARGE: [(&str, &str); 7] = [
    (
        "m.slang",
        "#include \"a.h\"\n#ifndef SMALL\n#include \"b.h\"\nimport c;\n#endif\n#include \"d.h\"\nimport e;\nvoid main() { printf(\"%d\\n\", A + D + five()); }\n",
    ),
    ("a.h", "#define SMALL\n#define A 100\n"),
    ("b.h", "#error this file is not needed\n"),
    ("c.slang", "#error this module is not needed\n"),
    ("d.h", "#include \"f.h\"\n#define D (F + 20)\n"),
    ("e.slang", "public int five() { return 5; }\n"),
    ("f.h", "#define F 3000\n"),
];

#[test]
fn files_behind_a_missing_one_are_asked_for_as_guesses() {
    let request = request_to_run("m.slang");
    let mut s = session(&[LARGE[0], LARGE[4]]);
    let a = s.compile(&request);
    assert_eq!(
        asked(&a),
        [
            ("a.h", false),
            ("b.h", true),
            ("c.slang", true),
            ("e.slang", true),
            // It is named in a file that is there, but that nobody has read yet.
            ("f.h", true),
        ]
    );
    assert_eq!(a.missing[2].need, Need::Import);
    assert_eq!(
        (&*a.missing[4].from, &*a.missing[4].written),
        ("d.h", "f.h")
    );
    // The file that was missing leaves out two of them, and nobody asks for these again.
    s.provide("a.h", "", LARGE[1].1);
    s.provide("f.h", "", LARGE[6].1);
    assert_eq!(asked(&s.compile(&request)), [("e.slang", false)]);
    s.provide("e.slang", "", LARGE[5].1);
    assert_eq!(run(&s.compile(&request)), "3125\n");
}

#[test]
fn a_host_may_follow_the_guesses_or_not() {
    let request = request_to_run("m.slang");
    let whole = session(&LARGE).compile(&request);
    let rounds = |follows: bool| {
        let mut s = Session::new();
        for round in 1.. {
            let a = s.compile(&request);
            if a.status != Status::NeedSource {
                assert_eq!((run(&a), pages(&a)), (run(&whole), pages(&whole)));
                assert_eq!(a.files, whole.files);
                return round;
            }
            for (path, is_guess) in asked(&a) {
                if let Some((_, text)) =
                    LARGE.iter().find(|f| f.0 == path && (follows || !is_guess))
                {
                    s.provide(path, "", text);
                }
            }
        }
        unreachable!()
    };
    // Without the guesses, a file is asked for only after the one before it.
    assert_eq!((rounds(true), rounds(false)), (4, 6));
}

#[test]
fn a_file_that_comes_late_changes_nothing() {
    let files = [
        ("late.h", "#pragma warning(disable: 30081)\n"),
        (
            "first.slang",
            "#include \"late.h\"\nint one() { return 1; }\n",
        ),
        (
            "second.slang",
            "int narrow(float x) { return x; }\n#include \"later.h\"\n",
        ),
        ("later.h", "#define TWICE 1\n#define TWICE 2\n"),
    ];
    let mut request = request("first.slang");
    request.modules[0].files.push(text("second.slang"));
    let whole = session(&files).compile(&request);
    assert_eq!(codes(&whole), ["E15400"]);
    // What the first file turns off stays off in the second one, whichever of all the files comes last.
    for late in 0..files.len() {
        let mut others = files.to_vec();
        let (path, content) = others.remove(late);
        let mut s = session(&others);
        assert_eq!(s.compile(&request).status, Status::NeedSource);
        s.provide(path, "", content);
        let a = s.compile(&request);
        assert_eq!(
            (a.status, pages(&a)),
            (whole.status, pages(&whole)),
            "{path}"
        );
        assert_eq!(a.files, whole.files);
        assert_eq!(a.reads, whole.reads);
    }
}

#[test]
fn mistakes_do_not_depend_on_the_order_in_which_files_come() {
    let files = [
        ("one.slang", "import a;\nimport b;\nvoid main() {}\n"),
        ("two.slang", "import c;\nvoid other() {}\n"),
        ("a.slang", "#include \"a.h\"\nint fa() { return A; }\n"),
        ("b.slang", "int fb() { return B; }\n"),
        ("c.slang", "int fc() { return C; }\n"),
        ("a.h", "// nothing\n"),
    ];
    let mut request = request("one.slang");
    let second = slag::ModuleRequest {
        files: List::from([text("two.slang")]),
        ..slag::ModuleRequest::default()
    };
    request.modules.push(second);
    let whole = session(&files).compile(&request);
    assert!(pages(&whole).contains("a.slang:2:19"));
    let names: Vec<&str> = whole.files.iter().map(|f| f.as_str()).collect();
    let order = [
        "one.slang",
        "a.slang",
        "a.h",
        "b.slang",
        "two.slang",
        "c.slang",
    ];
    assert_eq!(names, order);
    // Each file is once the one that comes first, with one file per call.
    for first in 0..files.len() {
        let mut s = Session::new();
        for k in 0..files.len() {
            assert_eq!(s.compile(&request).status, Status::NeedSource);
            let (path, content) = files[(first + k) % files.len()];
            s.provide(path, "", content);
        }
        let a = s.compile(&request);
        assert_eq!(
            (pages(&a), a.files),
            (pages(&whole), whole.files.clone()),
            "{first}"
        );
    }
}

#[test]
fn folders_are_searched_in_their_order() {
    let mut s = session(&[("a/main.slang", "#include \"x.h\"\nint f() { return X; }")]);
    let mut request = request("a/main.slang");
    request.search = List::from([text("lib"), text("/sys")]);
    let a = s.compile(&request);
    let candidates: Vec<&str> = a.missing[0].candidates.iter().map(|c| c.as_str()).collect();
    assert_eq!(candidates, ["a/x.h", "lib/x.h", "/sys/x.h"]);
    assert_eq!(a.missing[0].need, Need::Include);
    s.provide_absent("a/x.h");
    s.provide("lib/x.h", "", "#define X 1\n");
    assert_eq!(s.compile(&request).status, Status::Ok);
}

#[test]
fn a_backslash_leads_into_a_folder_on_every_system() {
    let main = "#include \".\\inc\\x.h\"\n#include \"inc/x.h\"\nint f() { return X; }";
    let mut s = session(&[("a\\main.slang", main)]);
    s.provide("a/inc/x.h", "", "#pragma once\nstatic const int X = 1;\n");
    let a = s.compile(&request("a/main.slang"));
    assert_eq!((a.status, codes(&a)), (Status::Ok, vec![]));
}

#[test]
fn backslashes_in_paths_separate_folders_everywhere() {
    let main = r#"
        import "lib\round.slang";
        #include "..\inc\x.h"
        void main() { printf("%d %d\n", area(2), X); }"#;
    let s = [
        ("src/main.slang", main),
        ("src/lib/round.slang", ROUND),
        ("inc/x.h", "#define X 7\n"),
    ];
    let a = session(&s).compile(&request_to_run("src/main.slang"));
    assert_eq!(run(&a), "12 7\n");
}

#[test]
fn a_file_that_does_not_exist_is_a_mistake() {
    let mut s = session(&[("m.slang", "import nothing;\nvoid main() {}")]);
    let mut request = request_to_run("m.slang");
    request.complete = true;
    let a = s.compile(&request);
    assert_eq!((a.status, codes(&a)), (Status::Failed, vec!["E00001"]));
    // The same session can do what is asked next.
    s.provide("nothing.slang", "", "");
    assert_eq!(s.compile(&request).status, Status::Ok);
}

#[test]
fn a_new_version_of_a_source_replaces_the_old_one() {
    let mut s = session(&[
        ("src/main.slang", MAIN),
        ("src/shapes/round.slang", ROUND),
        ("src/my_colors.slang", COLORS),
    ]);
    let request = request_to_run("src/main.slang");
    assert_eq!(run(&s.compile(&request)), "12 255\n");
    s.provide("src/my_colors.slang", "", "public int red() { return 1; }");
    assert_eq!(run(&s.compile(&request)), "12 1\n");
    s.provide("src/my_colors.slang", "", "public int blue() { return 1; }");
    let a = s.compile(&request);
    assert_eq!((a.status, codes(&a)), (Status::Failed, vec!["E30015"]));
}

#[test]
fn a_mistake_in_a_request_does_not_stay() {
    let mut s = session(&[("m.slang", "void main() { printf(\"yes\\n\"); }")]);
    let mut wrong = request_to_run("m.slang");
    wrong.entries[0].name = text("other");
    let a = s.compile(&wrong);
    assert_eq!((a.status, codes(&a)), (Status::Failed, vec!["E38000"]));
    assert_eq!(run(&s.compile(&request_to_run("m.slang"))), "yes\n");
    assert_eq!(codes(&s.compile(&wrong)), ["E38000"]);
}

/// `main` is wrong only for the types that it asks for, so the check of the module says nothing about it.
const LATE: &str = "interface IStep { associatedtype Next; }
struct Wrap<T : IStep> { T.Next next; int y; }
struct Loop : IStep { typedef Wrap<Loop> Next; int x; }
int value<T : IStep>() { Wrap<T> w; w.y = 1; return w.y; }
int size<T : IStep>() { return sizeof(Wrap<T>); }

interface IMake { static int make(int n); }
struct End : IMake { static int make(int n) { return n; } }
struct Pair<T : IMake> : IMake { static int make(int n) { return T.make(n) + 1; } }
int grown<T : IMake>(int n) { if (n == 0) return T.make(0); return grown<Pair<T>>(n - 1); }

interface INumber { static const int N; }
struct Zero : INumber { static const int N = 0; }
struct Of<T : INumber> { static const int M = 100 / T.N; }
int part<T : INumber>() { return Of<T>.M; }

RWStructuredBuffer<int> o;
[shader(\"compute\")]
[numthreads(1, 1, 1)]
void main()
{
    __target_switch
    {
    case metal: o[0] = WRONG; break;
    case wgsl: o[0] = WRONG + 1; break;
    default: o[0] = 7; break;
    }
}
[shader(\"compute\")]
[numthreads(1, 1, 1)]
void other() { o[0] = End.make(3); }";

/// The session remembers what it has found out about types, and says what is wrong with them only once.
#[test]
fn a_program_that_has_failed_changes_no_other_answer() {
    let ask = |entry: &str, langs: &[Lang]| {
        let mut r = request_to_run("late.slang");
        r.entries[0].name = text(entry);
        let code = |&l| Target::Code(CodeTarget::new(Platform::new(l)));
        r.targets = langs.iter().map(code).collect();
        r
    };
    let langs = [Lang::Metal, Lang::Wgsl, Lang::Hlsl];
    let requests = [
        ask("main", &langs[..1]),
        ask("main", &langs[1..2]),
        ask("main", &langs[2..]),
        ask("main", &langs),
        ask("other", &langs),
    ];
    for (wrong, code) in [
        ("value<Loop>()", "E41001"),
        ("size<Loop>()", "E41001"),
        ("grown<End>(3)", "E55207"),
        ("part<Zero>()", "E30002"),
    ] {
        let files = [("late.slang", LATE.replace("WRONG", wrong))];
        let alone = requests.each_ref().map(|r| session(&files).compile(r));
        let found = alone.each_ref().map(|a| (a.status, codes(a)));
        let failed = (Status::Failed, vec![code]);
        assert_eq!(found[..2], [failed.clone(), failed], "{wrong}");
        assert_eq!(found[2..3], [(Status::Ok, vec![])], "{wrong}");
        assert_eq!(found[4], (Status::Ok, vec![]), "{wrong}");

        // Together, each target gets what it gets alone.
        let bytes = |o: &slag::Output| o.code.iter().map(|c| c.bytes()).collect::<Vec<_>>();
        for (one, o) in alone.iter().zip(&alone[3].outputs) {
            let one = &one.outputs[0];
            assert_eq!((o.status, bytes(o)), (one.status, bytes(one)), "{wrong}");
        }
        assert!(codes(&alone[3]).iter().all(|c| *c == code), "{wrong}");

        let mut s = session(&files);
        for (i, before) in requests.iter().enumerate() {
            for (j, then) in requests.iter().enumerate() {
                s.compile(before);
                let what = format!("{wrong}, {j} after {i}");
                assert_same(&s.compile(then), &alone[j], &what);
            }
        }
        // It begins anew when a target has failed, and still comes to its end.
        for work in [100, 1000, 10_000] {
            let (answer, _) = in_pieces(&mut session(&files), &requests[3], work);
            assert_same(&answer, &alone[3], &format!("{wrong}, in pieces of {work}"));
        }
        // The host has given up the first request somewhere in the middle of it.
        let mut given_up = requests[3].clone();
        for work in (0..40).map(|i| 50 << (i / 4) | i << 3) {
            given_up.limits.work_per_call = Some(work);
            let mut s = session(&files);
            s.compile(&given_up);
            let what = format!("{wrong}, after {work} units of work");
            assert_same(&s.compile(&requests[1]), &alone[1], &what);
        }
    }
}

/// A session knows which calculations it has complained about, and the place of each. That is about the modules and the last request, not about the next one.
#[test]
fn a_request_hears_what_the_last_one_has_heard() {
    let files = [(
        "late.slang",
        "RWStructuredBuffer<int> o;
        struct Amount<let N : int> { static const int value = 1 << N; }
        int get<let N : int>() { return Amount<N>.value; }
        [shader(\"compute\")] [numthreads(1, 1, 1)] void main<let N : int>() { o[0] = N; }
        [shader(\"compute\")] [numthreads(1, 1, 1)] void other() { o[0] = get<40>(); }",
    )];
    for (lang, told) in [
        (Lang::Spirv, &["E30005"][..]),
        (Lang::Wgsl, &["E30005", "E56116"]),
    ] {
        let ask = |entry: &str| {
            let mut r = request_to_run("late.slang");
            r.entries[0].name = text(entry);
            r.targets = List::from([Target::Code(CodeTarget::new(Platform::new(lang)))]);
            r
        };
        // One calculates it in the request itself, one in the file, and one in the shader.
        let all = ["main<(1<<40)>", "main<Amount<40>.value>", "other"].map(ask);
        let alone = all.each_ref().map(|r| session(&files).compile(r));
        assert_eq!(codes(&alone[2]), told, "{lang:?}");
        for a in &alone {
            assert!(codes(a).contains(&"E30005"), "{lang:?}");
        }
        for first in 0..all.len() {
            for (next, r) in all.iter().enumerate() {
                let mut s = session(&files);
                s.compile(&all[first]);
                let what = format!("{lang:?}: {next} after {first}");
                assert_same(&s.compile(r), &alone[next], &what);
                assert_same(&s.compile(r), &alone[next], &what);
            }
        }
    }
}

/// A host finds the files one after the other, or has all of them from the last program. Behind a mistake that must not show.
#[test]
fn a_program_that_cannot_be_read_is_the_same_however_its_files_came() {
    let files = [
        ("main.slang", "import gone; import near; void f() {}"),
        ("near.slang", "#warning \"near\"\nimport far; import lost;"),
        ("far.slang", "#warning \"far\"\nimport last;"),
        ("last.slang", "#warning \"last\"\n"),
        ("two.slang", "import gone; import beside;"),
        ("beside.slang", "#warning \"beside\"\nimport last;"),
        ("parts.slang", "import far; __include one; __include two;"),
        ("one.slang", "import beside;"),
        ("two_parts.slang", "import beside; __include none;"),
        ("good.slang", "import last;"),
    ];
    for mains in [
        &["main"][..],
        &["parts"],
        &["two_parts"],
        &["main", "two"],
        &["good", "main", "two"],
        &["good", "two_parts", "two"],
        &["two", "main", "good"],
    ] {
        let mut r = request("");
        r.modules = mains
            .iter()
            .map(|m| ModuleRequest {
                files: List::from([text(&format!("{m}.slang"))]),
                ..ModuleRequest::default()
            })
            .collect();
        let mut slow = Session::new();
        let mut asked = Vec::new();
        let answer = loop {
            let a = slow.compile(&r);
            if a.status != Status::NeedSource {
                break a;
            }
            for path in a.missing.iter().flat_map(|m| m.candidates.iter()) {
                asked.push(path.clone());
                match files.iter().find(|(p, _)| *p == path.as_str()) {
                    Some((_, content)) => slow.provide(path, "", content),
                    None => slow.provide_absent(path),
                }
            }
        };
        assert_eq!(answer.status, Status::Failed);
        assert!(codes(&answer).contains(&"E00001"), "{mains:?}");
        let mut quick = session(&files);
        for path in &asked {
            if !files.iter().any(|(p, _)| *p == path.as_str()) {
                quick.provide_absent(path);
            }
        }
        assert_same(&answer, &quick.compile(&r), &format!("{mains:?}"));
        assert_same(&answer, &quick.compile(&r), &format!("{mains:?} again"));
    }
}

/// Otherwise a host would blame the other targets too, which have their code, and could run a program with holes.
#[test]
fn what_only_the_interpreter_lacks_is_said_about_it_alone() {
    let source = r#"RWStructuredBuffer<uint> b;
        [shader("compute")] [numthreads(1, 1, 1)]
        void run() {
            uint4 some = b[1];
            b[0] = spirv_asm {
                OpCapability DotProduct;
                OpCapability DotProductInputAll;
                result:$$uint = OpUDot $some $some
            };
        }"#;
    let mut r = request("main.slang");
    r.targets = List::from([
        Target::Code(CodeTarget::new(Platform::new(Lang::Spirv))),
        Target::Interpreter(CodeTarget::interpreter(Rules::Scalar)),
    ]);
    let a = session(&[("main.slang", source)]).compile(&r);
    assert_eq!((a.status, codes(&a)), (Status::Failed, vec!["S0001"]));
    assert_eq!(a.messages[0].targets[..], [1]);
    let [spirv, here] = &a.outputs[..] else {
        panic!("an output for each target");
    };
    assert_eq!((spirv.status, spirv.code.len()), (Status::Ok, 1));
    assert_eq!(here.status, Status::Failed);
    assert!(here.program.is_none() && here.reflection.is_none());
}

#[test]
fn an_entry_point_that_is_not_there_is_told_with_a_similar_name() {
    let mut s = session(&[("m.slang", "void shadeAll() { }\nvoid other() { }")]);
    let page = |s: &mut Session, name: &str| {
        let mut request = request_to_run("m.slang");
        request.entries[0].name = text(name);
        pages(&s.compile(&request))
    };
    assert_eq!(
        page(&mut s, "shadeall"),
        "error[E38000]: there is no function 'shadeall' to start
 --> m.slang:1:1
  |
1 | void shadeAll() { }
  | ^^^^ the module begins here
  |
help: did you mean 'shadeAll'?

"
    );
    assert!(!page(&mut s, "main").contains("did you mean"));
}

/// Each name is a text of its own, and what a lambda in one of them declares has nothing to do with the others.
#[test]
fn names_of_entry_points_can_contain_lambdas() {
    let source = "interface I { int get(); }
        struct Amount<let N : int> : I { int get() { return N; } }
        RWStructuredBuffer<int> o;
        [shader(\"compute\")] [numthreads(1, 1, 1)] void main<T : I>() { T t; o[0] = t.get(); }";
    let names = [
        "main<Amount<(() => 3)()>>",
        "main<Amount<(() => (() => (() => 3)())())()>>",
        "main<Amount<(() => { struct S { int x; int get() { return x; } }; S s = { 3 }; return s.get(); })()>>",
    ];
    let ask = |names: &[&str]| {
        let mut r = request_to_run("m.slang");
        let entry = |name: &&str| slag::EntryRequest {
            name: text(name),
            ..r.entries[0].clone()
        };
        r.entries = names.iter().map(entry).collect();
        r
    };
    let alone = names.map(|n| session(&[("m.slang", source)]).compile(&ask(&[n])));
    let mut s = session(&[("m.slang", source)]);
    for (name, alone) in names.iter().zip(&alone) {
        assert!(codes(alone).contains(&"E38000"), "{name}");
        assert_same(&s.compile(&ask(&[name])), alone, name);
    }
    assert_eq!(codes(&s.compile(&ask(&names))), ["E38000"; 3]);
}

/// Whoever only checks a module or reads its layout may leave open what the generic parameters of an entry point are.
#[test]
fn an_entry_point_with_open_parameters_is_a_mistake_only_for_code() {
    let source = "[shader(\"compute\")] [numthreads(1, 1, 1)] void main<T>() { }";
    let mut s = session(&[("m.slang", source)]);
    let mut request = request("m.slang");
    let code = CodeTarget::new(Platform::new(Lang::Spirv));
    let mut layout = code.clone();
    layout.only_layout = true;
    let (code, layout) = (Target::Code(code), Target::Code(layout));
    for (targets, wanted) in [
        (List::new(), &[][..]),
        (List::from([Target::None]), &[]),
        (List::from([layout.clone()]), &[]),
        (List::from([layout, code]), &["E38014"]),
    ] {
        request.targets = targets;
        assert_eq!(codes(&s.compile(&request)), wanted, "{:?}", request.targets);
    }
}

/// The check ends at the first module with a mistake, and the host says which warnings are mistakes.
#[test]
fn what_counts_as_a_mistake_can_change() {
    let unset = "int f() { int unset; return unset; }";
    let files = [
        ("m.slang", format!("import n;\n{unset}")),
        ("n.slang", format!("public {unset}")),
    ];
    let mut s = session(&files);
    let kind = request("m.slang");
    let mut strict = kind.clone();
    strict.warnings.all_are_errors = true;
    for (request, told) in [
        (&kind, ["E41016", "E41016"]),
        (&strict, ["E39999", "E41016"]),
        (&kind, ["E41016", "E41016"]),
    ] {
        let answer = s.compile(request);
        assert_eq!(codes(&answer), told);
        assert_same(&answer, &session(&files).compile(request), "m.slang");
    }
}

#[test]
fn a_request_can_be_limited() {
    let mut s = session(&[("m.slang", include_str!("programs/generics.slang"))]);
    let mut request = request_to_run("m.slang");
    request.limits.work_per_request = Some(1000);
    assert_eq!(s.compile(&request).status, Status::Limit);
    request.limits.work_per_request = None;
    request.limits.bytes_per_session = Some(100_000);
    assert_eq!(s.compile(&request).status, Status::Limit);
    request.limits.bytes_per_session = None;
    assert_eq!(s.compile(&request).status, Status::Ok);
}

#[test]
fn messages_come_in_the_order_of_inclusion() {
    let files = [
        (
            "m.slang",
            "import second;\n#include \"first.h\"\nvoid f() { a; }",
        ),
        ("first.h", "void g() { b; }\n"),
        (
            "second.slang",
            "public void h() { int unused = 1; if (unused == 2) unused == 3; }",
        ),
    ];
    let one = session(&files).compile(&request("m.slang"));
    let mut turned = files;
    turned.reverse();
    let two = session(&turned).compile(&request("m.slang"));
    assert_eq!(codes(&one), ["E30015", "E30015", "E30058"]);
    let of = |i: usize| one.messages[i].rows.as_str().split('\t').nth(2).unwrap();
    assert_eq!(
        [of(0), of(1), of(2)],
        ["m.slang", "first.h", "second.slang"]
    );
    assert_eq!(pages(&one), pages(&two));
}

#[test]
fn a_module_that_may_change_has_to_be_asked_for() {
    let main = "import inner;\nint f() { return g(); }";
    let inner = "[ExperimentalModule]\nmodule inner;\npublic int g() { return 1; }";
    let mut s = session(&[("main.slang", main), ("inner.slang", inner)]);
    let mut r = request("main.slang");
    let refused = s.compile(&r);
    assert_eq!(codes(&refused), ["E00104"], "{}", pages(&refused));
    assert_eq!(refused.messages[0].place.line, 1);
    r.experimental = true;
    let a = s.compile(&r);
    assert!(a.messages.is_empty(), "{}", pages(&a));
}

/// Where a program finds each module that comes with upstream's compiler, and the folder and the file of its source.
const UPSTREAM: &[(&str, &str, &str)] = &[
    ("experimental/workgraph", "experimental", "workgraph.slang"),
    ("slang/collections", "collections", "collections.slang"),
    ("slang/functional", "functional", "functional.slang"),
    ("slang/neural", "neural", "neural.slang"),
    ("slang/numerics", "numerics", "numerics.slang"),
    ("slang/numerics/__builtin", "numerics", "__builtin.slang"),
    (
        "slang/numerics/__builtin_differentiable",
        "numerics",
        "__builtin-differentiable.slang",
    ),
    (
        "slang/numerics/differentiable",
        "numerics",
        "differentiable.slang",
    ),
    (
        "slang/raytracing/portable",
        "raytracing/portable",
        "raytracing.slang",
    ),
];

/// A program that brings the modules of upstream with it gets them instead of those that come with slag.
///
/// ```sh
/// SLAG_UPSTREAM_MODULES=<upstream>/source/standard-modules cargo test -p slag --test session -- --ignored
/// ```
#[test]
#[ignore = "needs the source of upstream"]
fn modules_of_upstream_can_be_read_from_their_source() {
    let all =
        std::env::var_os("SLAG_UPSTREAM_MODULES").expect("SLAG_UPSTREAM_MODULES names a folder");
    let mut files: Vec<(String, String)> = Vec::new();
    for (name, folder, main) in UPSTREAM {
        let folder = std::path::Path::new(&all).join(folder);
        let around = name.rsplit_once('/').unwrap().0;
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            let file = path.file_name().unwrap().to_str().unwrap();
            if file.ends_with(".slang") {
                let text = std::fs::read_to_string(&path).unwrap();
                files.push((format!("lib/{around}/{file}"), text));
            }
        }
        let text = std::fs::read_to_string(folder.join(main)).unwrap();
        files.push((format!("lib/{name}.slang"), text));
    }
    for (name, ..) in UPSTREAM {
        files.push(("main.slang".into(), format!("import \"{name}\";")));
        let mut r = request("main.slang");
        r.experimental = true;
        r.complete = true;
        r.search.push(text("lib"));
        let a = session(&files).compile(&r);
        assert_eq!(a.status, Status::Ok, "{name}: {}", pages(&a));
        let file = format!("lib/{name}.slang");
        assert!(a.files.iter().any(|f| f.as_str() == file), "{:?}", a.files);
        files.pop();
    }
}

#[test]
fn a_broken_import_is_reported_at_the_import() {
    let a = session(&[
        ("m.slang", "import part;\nvoid f() { unknown; }"),
        ("part.slang", "int g() { return x; }"),
    ])
    .compile(&request("m.slang"));
    // What follows from the broken module is not worth a message.
    assert_eq!(codes(&a), ["E39999", "E30015"]);
    assert!(a.messages[0].text.contains("'part'"));
}

/// Whoever makes an edit opens the file by the name that the host gave, and knows nothing of `#line`.
/// The text of a macro also belongs to its other calls, so nobody should change it because of one of them.
#[test]
fn edits_are_for_the_files_as_they_are() {
    let source = "#line 100 \"other.slang\"
float plain(float colour) { return color; }
#define WRONG(x) lenght(x)
#define SAME(x) x
float inside(float2 v) { return WRONG(v); }
float given(float2 v) { return SAME(lenght(v)); }
";
    let a = session(&[("main.slang", source)]).compile(&request("main.slang"));
    let found: Vec<(&str, u32, String)> = a
        .messages
        .iter()
        .map(|m| {
            let edits = m.fixes.iter().map(|f| {
                let p = &f.place;
                let (path, new) = (&p.path, &f.replacement);
                format!("{path}:{}:{}-{} {new}", p.line, p.column, p.end_column)
            });
            (m.place.path.as_str(), m.place.line, edits.collect())
        })
        .collect();
    assert_eq!(
        found,
        [
            ("other.slang", 100, "main.slang:2:36-41 colour".into()),
            ("other.slang", 103, String::new()),
            ("other.slang", 104, "main.slang:6:37-43 length".into()),
        ]
    );
    let help = a.messages.iter().map(|m| m.help.len());
    assert!(help.eq([1, 1, 1]));
}

/// Whoever takes over the edits of an editor must not get names that do not exist, or that mean something else.
#[test]
fn a_program_with_the_names_of_other_languages_is_right_after_all_edits() {
    let source = include_str!("messages/names_of_other_languages.slang");
    let a = session(&[("main.slang", source)]).compile(&request("main.slang"));
    let mut lines: Vec<String> = source.lines().map(String::from).collect();
    let mut fixes: Vec<_> = a.messages.iter().flat_map(|m| m.fixes.iter()).collect();
    assert!(fixes.len() > 100, "{}", fixes.len());
    // From the end, so that the places before stay as they are.
    fixes.sort_by_key(|f| std::cmp::Reverse((f.place.line, f.place.column)));
    for f in fixes {
        let columns = f.place.column as usize - 1..f.place.end_column as usize - 1;
        lines[f.place.line as usize - 1].replace_range(columns, &f.replacement);
    }
    let right = lines.join("\n");
    let a = session(&[("main.slang", &right)]).compile(&request("main.slang"));
    assert_eq!(a.status, Status::Ok, "{}", pages(&a));
}

#[test]
fn warnings_can_be_turned_off_and_raised() {
    let source = "void f(float x)\n{\n    int a = x;\n#pragma warning(disable : 30081)\n    int b = x;\n#pragma warning(default : 30081)\n    int c = x;\n}";
    let mut s = session(&[("m.slang", source)]);
    let mut r = request("m.slang");
    let a = s.compile(&r);
    assert_eq!(
        (a.status, codes(&a)),
        (Status::Ok, vec!["E30081", "E30081"])
    );
    r.warnings = WarningRules {
        errors: List::from([30081]),
        ..WarningRules::default()
    };
    assert_eq!(s.compile(&r).status, Status::Failed);
    r.warnings = WarningRules {
        hidden: List::from([30081]),
        ..WarningRules::default()
    };
    let a = s.compile(&r);
    assert_eq!((a.status, codes(&a)), (Status::Ok, vec![]));
}

/// A module reads its files one after another, and an imported module starts anew.
#[test]
fn warnings_stay_off_in_the_files_that_a_module_reads_next() {
    let narrowed = |name: &str| format!("int {name}(float x) {{ int a = x; return a; }}\n");
    let part = |name: &str| format!("implementing m;\n{}", narrowed(name));
    let off = "#pragma warning(disable : 30081)\n";
    let on = "#pragma warning(default : 30081)\n";
    let codes_of = |first: String| {
        let after_it = format!("{}{on}", part("b"));
        let mut s = session(&[
            ("m.slang", &first),
            ("b.slang", &after_it),
            ("c.slang", &part("c")),
            ("other.slang", &narrowed("other")),
        ]);
        codes(&s.compile(&request("m.slang")))
            .iter()
            .map(|c| c.to_string())
            .collect::<Vec<_>>()
    };
    let includes = "module m;\n__include b;\n__include c;\n";
    assert_eq!(codes_of(includes.into()), ["E30081", "E30081"]);
    assert_eq!(codes_of(format!("{includes}{off}")), ["E30081"]);
    let import = "module m;\nimport other;\n";
    assert_eq!(codes_of(format!("{import}{off}")), ["E30081"]);
}

#[test]
fn a_namespace_goes_on_in_the_modules_that_are_imported() {
    let mut s = session(&[
        (
            "m.slang",
            "import part;\nnamespace a.b { int f() { return g() * 10; } }\nusing a.b;\nvoid main() { printf(\"%d %d %d\\n\", f(), g(), a.b.g()); }",
        ),
        (
            "part.slang",
            "namespace a.b { public int g() { return 4; } }",
        ),
    ]);
    assert_eq!(run(&s.compile(&request_to_run("m.slang"))), "40 4 4\n");
}

#[test]
fn code_in_a_markdown_file_is_a_module() {
    let text = "# Colors\n\nWe need `red`.\n\n```slang\npublic int red() { return 7; }\n```\n\n```sh\nnot slang\n```\n";
    let mut s = session(&[
        (
            "m.slang",
            "import colors;\nvoid main() { printf(\"%d\\n\", red()); }",
        ),
        ("colors.slang.md", text),
    ]);
    s.provide_absent("colors.slang");
    assert_eq!(run(&s.compile(&request_to_run("m.slang"))), "7\n");
}

#[test]
fn macros_of_the_request_are_known() {
    let mut s = session(&[(
        "m.slang",
        "void main() { printf(\"%d\\n\", N + (EMPTY 1)); }",
    )]);
    let mut r = request_to_run("m.slang");
    r.defines = List::from([(text("N"), text("41")), (text("EMPTY"), text(""))]);
    assert_eq!(run(&s.compile(&r)), "42\n");
}

#[test]
fn the_host_decides_whether_both_operands_are_computed() {
    let source = "static int calls = 0;
        bool say(bool v) { calls++; return v; }
        void main() {
            bool a = say(false) && say(true);
            bool b = say(true) || say(false);
            bool c = say(true) ? say(false) : say(true);
            printf(\"%d %d %d %d\", calls, a, b, c);
        }";
    let mut r = request_to_run("m.slang");
    let mut s = session(&[("m.slang", source)]);
    assert_eq!(run(&s.compile(&r)), "4 0 1 0");
    r.evaluate_both = true;
    assert_eq!(run(&s.compile(&r)), "6 0 1 0");
}

#[test]
fn files_with_one_identity_are_one_file() {
    let mut s = session(&[(
        "m.slang",
        "#include \"a/x.h\"\n#include \"b/x.h\"\nvoid main() { printf(\"%d\\n\", x); }",
    )]);
    s.provide("a/x.h", "same", "#pragma once\nstatic const int x = 4;\n");
    s.provide("b/x.h", "same", "#pragma once\nstatic const int x = 4;\n");
    assert_eq!(run(&s.compile(&request_to_run("m.slang"))), "4\n");
}

#[test]
fn a_broken_file_costs_no_further_sources() {
    let mut s = session(&[("m.slang", "import part;\n#include \"more.h\"\nint x = = 1;")]);
    s.provide("more.h", "", "");
    let a = s.compile(&request("m.slang"));
    assert_eq!(a.status, Status::Failed);
    assert_eq!(codes(&a), ["E20002"]);

    // The files of a request are read together, so the first one waits for the second one too.
    s.provide("m.slang", "", "import part;");
    s.provide("n.slang", "", "int y = = 1;");
    let mut two = request("m.slang");
    two.modules.push(request("n.slang").modules[0].clone());
    let a = s.compile(&two);
    assert_eq!(a.status, Status::Failed);
    assert_eq!(codes(&a), ["E20002"]);

    let a = s.compile(&request("m.slang"));
    assert_eq!(a.status, Status::NeedSource);
}

const TUNED: &str = r#"
extern static const int size;
extern static const bool isFast = false;
interface IStep { int step(int x); }
struct Plain : IStep { int step(int x) { return x + 1; } }
extern struct Step : IStep = Plain;
[shader("compute")]
[numthreads(size, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    int table[size];
    table[id.x] = Step().step(int(id.x));
    if (id.x == size - 1)
        printf("%d %d %d\n", size, table[size - 1], isFast ? 1 : 0);
}
"#;

/// A request in which the second file has what the first one leaves open.
fn tuned(file: &str) -> slag::Request {
    let mut r = request_to_run("tuned.slang");
    r.modules.push(request(file).modules[0].clone());
    r
}

#[test]
fn a_module_of_the_request_supplies_what_another_one_leaves_open() {
    let mut s = session(&[
        ("tuned.slang", TUNED),
        ("small.slang", "export static const int size = 2;"),
        (
            "large.slang",
            "import tuned;\nstruct Double : IStep { int step(int x) { return x * 2; } }\nexport struct Step : IStep = Double;\nexport static const int size = 8;\nexport static const bool isFast = true;",
        ),
    ]);
    for _ in 0..2 {
        assert_eq!(run(&s.compile(&tuned("small.slang"))), "2 2 0\n");
        assert_eq!(run(&s.compile(&tuned("large.slang"))), "8 14 1\n");
    }
}

#[test]
fn a_derivative_belongs_to_what_the_request_supplies() {
    let source = r#"
        interface ICurve : IDifferentiable { [Differentiable] float at(float x); }
        struct Line : ICurve { float a; [Differentiable] float at(float x) { return (a + 5) * x; } }
        extern struct Curve : ICurve = Line;
        extern static const int count = 1;
        struct Held : IDifferentiable { Curve c; float w; }
        [Differentiable] float power(float x) { float y = x; [MaxIters(count)] for (int i = 0; i < count; i++) y *= x; return y; }
        [Differentiable] float use(Held h, float x) { return h.c.at(power(x)) * h.w; }
        void main()
        {
            Held h = {};
            h.w = 2;
            var p = diffPair(h);
            var x = diffPair(3.0);
            bwd_diff(use)(p, x, 1.0);
            printf("%f %f %f\n", fwd_diff(use)(diffPair(h), diffPair(3.0, 1.0)).d, x.d, p.d.w);
        }
    "#;
    let bent = "import tuned;
        struct Bent : ICurve { float a; float b; [Differentiable] float at(float x) { return x * x + a; } }
        export struct Curve : ICurve = Bent;
        export static const int count = 2;";
    let mut s = session(&[
        ("tuned.slang", source),
        ("none.slang", "static const int other = 2;"),
        ("bent.slang", bent),
    ]);
    // 5x^2 * w, and then (x^3)^2 * w.
    for _ in 0..2 {
        assert_eq!(
            run(&s.compile(&tuned("none.slang"))),
            "60.000000 60.000000 45.000000\n"
        );
        assert_eq!(
            run(&s.compile(&tuned("bent.slang"))),
            "2916.000000 2916.000000 729.000000\n"
        );
    }
}

#[test]
fn what_nobody_supplies_is_reported_for_every_request() {
    let mut s = session(&[("tuned.slang", TUNED)]);
    let request = request_to_run("tuned.slang");
    let first = s.compile(&request);
    assert_eq!(codes(&first), ["E45001"]);
    assert!(first.messages[0].text.contains("'size'"));
    assert_eq!(pages(&s.compile(&request)), pages(&first));

    // A file that is only checked needs no value.
    let mut checked = request.clone();
    checked.targets = List::from([slag::Target::None]);
    assert_eq!(s.compile(&checked).status, Status::Ok);
}
