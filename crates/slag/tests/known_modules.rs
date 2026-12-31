//! A session remembers what the check of a module has found, for the next program with the same module, and a host can give that to another session.
//! No answer may show that.
//!
//! What a program uses is looked at again in any case, so most of these functions are there for nobody.

mod common;

use common::*;
use slag::base::List;
use slag::base::digest::digest;
use slag::ir::{Lang, Platform, Stage};
use slag::{Answer, CodeTarget, EntryRequest, Request, Session, Status, Target};

/// A session with the files that it has.
struct Host {
    session: Session,
    files: Vec<(String, String)>,
}

impl Host {
    fn new(files: &[(&str, &str)]) -> Host {
        let mut host = Host {
            session: Session::new(),
            files: Vec::new(),
        };
        for (path, text) in files {
            host.set(path, text);
        }
        host
    }
    /// Gives the session a file, or a new text for one that it has.
    fn set(&mut self, path: &str, text: &str) {
        self.session.provide(path, "", text);
        self.files.retain(|(p, _)| p != path);
        self.files.push((path.into(), text.into()));
    }
    /// The answer of the session. A new session has to give the same one, with and without what this one has found out.
    fn ask(&mut self, request: &Request) -> Answer {
        let answer = self.session.compile(request);
        self.compare(request, &answer);
        answer
    }
    fn compare(&mut self, request: &Request, answer: &Answer) {
        let what = &request.modules[0].files[0];
        let mut new = session(&self.files);
        assert_same(answer, &new.compile(request), what);
        let mut new = session(&self.files);
        assert!(new.provide_checks(&self.session.checks()));
        assert_same(answer, &new.compile(request), what);
    }
    /// The numbers of the messages.
    fn told(&mut self, request: &Request) -> Vec<String> {
        let answer = self.ask(request);
        codes(&answer).iter().map(|c| c.to_string()).collect()
    }
}

fn target(lang: Lang) -> Target {
    Target::Code(CodeTarget::new(Platform::new(lang)))
}

/// A request for the code of the compute shader `run`.
fn shader(file: &str) -> Request {
    let mut r = request(file);
    r.entries.push(EntryRequest {
        module: 0,
        name: text("run"),
        stage: Some(Stage::Compute),
        arguments: Default::default(),
    });
    r.targets[0] = target(Lang::Metal);
    r
}

fn with(mut r: Request, name: &str, value: &str) -> Request {
    r.defines.push((text(name), text(value)));
    r
}

/// A file with a compute shader that stores one number.
fn main(imports: &str, number: &str) -> String {
    let lines: String = imports
        .split(' ')
        .map(|m| format!("import {m};\n"))
        .collect();
    format!(
        "{lines}RWStructuredBuffer<float> b;\n[numthreads(1, 1, 1)] void run() {{ b[0] = {number}; }}\n"
    )
}

/// Each module is a program of its own first. So its result is there when the program that uses it has a mistake too.
#[test]
fn the_programs_of_all_tests_are_the_same_beside_known_modules() {
    let mut known = 0;
    let mut check = |files: &[(String, String)], request: &Request| {
        let mut host = Host::new(&[]);
        for (path, text) in files {
            host.set(path, text);
        }
        // The second time, the file that uses them is known as well.
        for _ in 0..2 {
            for (path, _) in files.iter().skip(1) {
                let mut alone = request.clone();
                alone.modules[0].files[0] = text(path);
                alone.entries = List::new();
                alone.targets = List::from([Target::None]);
                known += usize::from(host.ask(&alone).status == Status::Ok);
            }
            host.ask(request);
        }
    };
    for_all("programs", |file, _| request_to_run(file), &mut check);
    for_all("messages", |file, _| request(file), &mut check);
    assert!(known > 40, "{known}");
}

/// Questions that the check would have answered come up while the program is put together. When they are nested too deeply there, that begins once more.
#[test]
fn long_chains_in_a_known_module_change_nothing() {
    let mut module = String::from("public int first(int x) { return x * 2; }\n");
    for i in 0..300 {
        module += &format!("typedef T{} T{i};\n", i + 1);
        module += &format!("public static const int C{i} = C{} + 1;\n", i + 1);
    }
    module += "struct T300 { int x; };
        public static const int C300 = 5;
        public int chained(int x) { T0 t = { x }; return first(t.x) + C1; }";
    let program = |value: &str| format!("import m; void main() {{ printf(\"%d\\n\", {value}); }}");
    let mut host = Host::new(&[
        ("m.slang", &module),
        ("one.slang", &program("first(2) + chained(3) + C0")),
        ("two.slang", &program("first(4)")),
    ]);
    for (file, printed) in [
        ("two.slang", "8\n"),
        ("one.slang", "619\n"),
        ("two.slang", "8\n"),
        ("one.slang", "619\n"),
    ] {
        assert_eq!(run(&host.ask(&request_to_run(file))), printed);
    }
}

/// The check of the module finds out that the shader computes its constants. A program that leaves the check out has to compute them all the same.
#[test]
fn a_known_module_can_have_constants_that_are_computed() {
    let module = "public interface IRows { static const int count; }
        public int asked() { return 3; }
        public struct Computed : IRows { public static const int count = asked(); }
        public int from<R : IRows>(int i) { return R.count + i; }";
    let program = |value: &str| format!("import m; void main() {{ printf(\"%d\\n\", {value}); }}");
    let mut host = Host::new(&[
        ("m.slang", module),
        ("one.slang", &program("from<Computed>(4)")),
        ("two.slang", &program("from<Computed>(5)")),
    ]);
    for (file, printed) in [
        ("one.slang", "7\n"),
        ("two.slang", "8\n"),
        ("one.slang", "7\n"),
    ] {
        assert_eq!(run(&host.ask(&request_to_run(file))), printed);
    }
}

/// Whether the module is checked decides what is read of the library. Only the variables that the program uses belong to it.
#[test]
fn a_program_has_the_built_in_variables_that_it_uses() {
    let shader_that_stores = |value: &str| {
        format!(
            "import glsl; import m; RWStructuredBuffer<uint> out;
            [numthreads(4, 1, 1)] void run() {{ out[gl_GlobalInvocationID.x] = {value}; }}"
        )
    };
    let mut host = Host::new(&[
        (
            "m.slang",
            "import glsl;
            public uint inside() { return gl_LocalInvocationID.x; }
            public float4 unused() { return gl_FragCoord; }",
        ),
        ("one.slang", &shader_that_stores("inside()")),
        ("two.slang", &shader_that_stores("2")),
    ]);
    for file in ["one.slang", "two.slang", "one.slang"] {
        let mut request = shader(file);
        request.targets = [Lang::Spirv, Lang::Glsl, Lang::Metal].map(target).into();
        assert_eq!(host.told(&request), [""; 0]);
    }
}

/// A module with many functions and a program for some of them.
fn large_program() -> [(&'static str, String); 3] {
    let functions = (0..200).map(|i| format!("public int f{i}(int x) {{ return x * {i} + 1; }}\n"));
    let large = format!("module large;\n{}", functions.collect::<String>());
    [
        ("large.slang", large),
        ("one.slang", main("large", "f1(1)")),
        ("two.slang", main("large", "f7(2)")),
    ]
}

#[test]
fn a_known_module_costs_less() {
    let files = large_program();
    let mut host = Host::new(&files.each_ref().map(|(path, text)| (*path, text.as_str())));
    host.ask(&shader("one.slang"));
    // A macro that no file looks at changes nothing.
    let two = with(shader("two.slang"), "ELSEWHERE", "1");
    let (_, new) = in_pieces(&mut session(&host.files), &two, 200);
    let (_, again) = in_pieces(&mut host.session, &two, 200);
    assert!(4 * again < new, "{again} calls instead of {new}");
}

/// A target sees what the program has become, and that does not depend on what is known about its modules.
#[test]
fn a_program_that_a_target_refuses_is_not_checked_again() {
    let files = large_program();
    let mut host = Host::new(&files.each_ref().map(|(path, text)| (*path, text.as_str())));
    host.set("double.slang", &main("large", "int(double(f7(2)) / 3)"));
    host.ask(&shader("one.slang"));
    let request = shader("double.slang");
    let (_, new) = in_pieces(&mut session(&host.files), &request, 200);
    let (answer, again) = in_pieces(&mut host.session, &request, 200);
    assert_eq!(answer.status, Status::Failed);
    assert!(4 * again < new, "{again} calls instead of {new}");
}

/// A host that ships its shaders can keep the results next to them, and the folder has another name on every device.
#[test]
fn saved_results_are_good_wherever_the_files_are() {
    let files = large_program();
    let mut first = session(&files);
    first.compile(&with(shader("one.slang"), "ELSEWHERE", "1"));
    let saved = first.checks();
    let files = files.map(|(path, text)| (format!("other/folder/{path}"), text));
    let one = shader("other/folder/one.slang");
    let (_, new) = in_pieces(&mut session(&files), &one, 200);
    let mut next = session(&files);
    assert!(next.provide_checks(&saved));
    let (answer, again) = in_pieces(&mut next, &one, 200);
    assert!(4 * again < new, "{again} calls instead of {new}");
    assert_same(&answer, &session(&files).compile(&one), "one.slang");
    // It has found nothing that the host does not have.
    assert_eq!(next.checks(), saved);
}

#[test]
fn a_host_can_name_its_macros_in_any_order() {
    let files = [
        (
            "tiled.slang",
            "module tiled;\n#if TILES > LIGHTS\npublic static const int COUNT = TILES;\n#endif\n"
                .into(),
        ),
        ("main.slang", main("tiled", "COUNT")),
    ];
    let saved = |macros: [(&str, &str); 2]| {
        let mut s = session(&files);
        let request = macros
            .iter()
            .fold(shader("main.slang"), |r, (name, value)| {
                with(r, name, value)
            });
        assert_eq!(s.compile(&request).status, Status::Ok);
        s.checks()
    };
    // The library knows none of these names, so they get their numbers from the host.
    let one = saved([("TILES", "2"), ("LIGHTS", "1")]);
    assert_eq!(one, saved([("LIGHTS", "1"), ("TILES", "2")]));
    assert_ne!(one, saved([("LIGHTS", "1"), ("TILES", "3")]));
}

/// `__FILE__` makes a path a part of the module.
#[test]
fn a_saved_result_does_not_name_another_file() {
    let program = |folder: &str| {
        [
            (
                format!("{folder}/named.slang"),
                "module named;\npublic void say() { printf(__FILE__); }\n".into(),
            ),
            (format!("{folder}/main.slang"), main("named", "1")),
        ]
    };
    let mut first = session(&program("one"));
    let told = |s: &mut Session, folder: &str| {
        let answer = s.compile(&shader(&format!("{folder}/main.slang")));
        assert_eq!(answer.status, Status::Ok);
        whole(&answer)
    };
    assert!(told(&mut first, "one").contains("one/named.slang"));
    let mut next = session(&program("two"));
    assert!(next.provide_checks(&first.checks()));
    let answer = told(&mut next, "two");
    assert_eq!(answer, told(&mut session(&program("two")), "two"));
    assert!(answer.contains("two/named.slang"));
}

/// Two files have the same text, and a host says whether they are the same file. With `#pragma once` that makes a difference.
#[test]
fn a_saved_result_knows_which_files_are_the_same() {
    let header = "#pragma once
#ifdef SEEN
public int idle(int x) { int unset; return unset + x; }
#else
#define SEEN
#endif
";
    let host = |identity: &str| {
        let mut s = session(&[
            (
                "twice.slang",
                "module twice;\n#include \"a.h\"\n#include \"b.h\"\n".into(),
            ),
            ("main.slang", main("twice", "1")),
        ]);
        s.provide("a.h", "a.h", header);
        s.provide("b.h", identity, header);
        s
    };
    let request = shader("main.slang");
    for (before, now, expected) in [("a.h", "b.h", &["E41016"][..]), ("b.h", "a.h", &[])] {
        let mut first = host(before);
        first.compile(&request);
        let mut next = host(now);
        assert!(next.provide_checks(&first.checks()));
        assert_eq!(codes(&next.compile(&request)), expected, "{before} {now}");
    }
}

/// The results of a program with two warnings.
fn results() -> (Vec<(String, String)>, List<u8>) {
    let noise = "module noise;
public float first(float x) { float unset; return unset + x; }
#define HALF(x) (x / 0)
public int second(int x) { return HALF(x); }
public void third() { printf(\"third\"); }
";
    let files = [
        ("noise.slang", noise.to_string()),
        ("main.slang", main("noise", "1")),
    ];
    let mut s = session(&files);
    let answer = s.compile(&shader("main.slang"));
    assert_eq!(answer.messages.len(), 2, "{}", pages(&answer));
    (
        files.map(|(path, text)| (path.into(), text)).into(),
        s.checks(),
    )
}

/// Puts the sum over the bytes to their end.
fn sum_up(saved: &mut List<u8>) {
    let end = saved.len() - 32;
    let sum = digest(&saved[..end]);
    saved[end..].copy_from_slice(&sum.0);
}

#[test]
fn damaged_results_are_not_taken() {
    let (_, saved) = results();
    let is_taken = |bytes: &[u8]| Session::new().provide_checks(bytes);
    assert!(is_taken(&saved));
    assert!(is_taken(&Session::new().checks()));
    for i in 0..saved.len() {
        let mut damaged = saved.clone();
        damaged[i] ^= 1;
        assert!(!is_taken(&damaged), "{i}");
        assert!(!is_taken(&saved[..i]), "{i}");
    }
    // Another version writes its own name behind these words.
    let mut other = saved.clone();
    other[b"slag checks\n".len()] ^= 1;
    sum_up(&mut other);
    assert!(!is_taken(&other));
}

/// Whoever can write the file of a host can also write the sum over it.
#[test]
fn forged_results_do_no_harm() {
    let (files, saved) = results();
    let request = shader("main.slang");
    let head = Session::new().checks().len() - 32;
    for i in head..saved.len() - 32 {
        for change in [1, 0x40, 0x80, 0xff] {
            let mut forged = saved.clone();
            forged[i] ^= change;
            sum_up(&mut forged);
            let mut s = session(&files);
            s.provide_checks(&forged);
            assert_eq!(s.compile(&request).status, Status::Ok, "{i} {change}");
        }
    }
}

/// What was of no use for the longest time goes first.
#[test]
fn saved_results_do_not_grow_without_end() {
    let long = "long ".repeat(10_000);
    let module = |i| format!("public void say() {{ printf(\"{i} {long}\"); }}");
    let files: Vec<_> = (0..60)
        .map(|i| (format!("m{i}.slang"), module(i)))
        .collect();
    let mut s = session(&files);
    for (path, _) in &files {
        for path in [path, "m0.slang"] {
            assert_eq!(s.compile(&request(path)).status, Status::Ok);
        }
    }
    let saved = s.checks();
    let size = saved.len();
    assert!((500_000..1_100_000).contains(&size), "{size}");
    for (file, is_known) in [("m0.slang", true), ("m1.slang", false), ("m59.slang", true)] {
        let mut next = session(&files);
        assert!(next.provide_checks(&saved));
        next.compile(&request(file));
        assert_eq!(next.checks() == saved, is_known, "{file}");
    }
    // What only saves time must not take the room that a program needs.
    let mut small = request("m0.slang");
    let mut new = session(&files[..1]);
    new.compile(&small);
    small.limits.bytes_per_session = Some(2 * new.bytes() as u64);
    let mut next = session(&files[..1]);
    assert!(next.provide_checks(&saved));
    assert_eq!(next.compile(&small).status, Status::Ok);
}

/// What only saves time must not take the room that a program needs, also when it has just come.
#[test]
fn what_the_last_program_has_left_makes_room_for_the_next_one() {
    let long = "long ".repeat(50_000);
    let files = [
        (
            "last.slang",
            format!("public void say() {{ printf(\"{long}\"); }}"),
        ),
        ("next.slang", main("large", "f1(1)")),
        ("large.slang", large_program()[0].1.clone()),
    ];
    let mut next = shader("next.slang");
    let least = least(|bytes| {
        next.limits.bytes_per_session = Some(bytes);
        session(&files[1..]).compile(&next).status == Status::Ok
    });
    // Results may take an eighth of the limit.
    next.limits.bytes_per_session = Some(least / 7 * 8 + 8);
    let mut s = session(&files[..1]);
    assert_eq!(s.compile(&request("last.slang")).status, Status::Ok);
    s.forget();
    for (path, text) in &files[1..] {
        s.provide(path, "", text);
    }
    assert_eq!(s.compile(&next).status, Status::Ok);
}

/// A program with a mistake is checked once more without what is known, and the host still waits for one call only.
#[test]
fn a_program_that_is_checked_again_takes_no_longer_call() {
    let [large, one, _] = large_program();
    let files = [
        large,
        one,
        ("wrong.slang", main("large", "f7(2) + f200(1)")),
    ];
    let mut wrong = shader("wrong.slang");
    let least = least(|work| {
        wrong.limits.work_per_call = Some(work);
        session(&files).compile(&wrong).status == Status::Failed
    });
    wrong.limits.work_per_call = Some(least);
    let mut s = session(&files);
    s.compile(&shader("one.slang"));
    assert_eq!(s.compile(&wrong).status, Status::Paused);
    let a = s.compile(&wrong);
    assert_same(&a, &session(&files).compile(&wrong), "wrong.slang");
}

#[test]
fn the_warnings_of_a_known_module_come_again() {
    let noise = "module noise;
public float first(float x) { float unset; return unset + x; }
public float second(float x) { float unset; return unset - x; }
";
    let mut host = Host::new(&[
        ("noise.slang", noise),
        ("one.slang", &main("noise", "1")),
        ("two.slang", &main("noise", "first(2)")),
    ]);
    for file in ["one.slang", "two.slang"] {
        let mut r = shader(file);
        // A message that belongs to one of them would say so.
        r.targets.push(target(Lang::Hlsl));
        assert_eq!(host.told(&r), ["E41016", "E41016"], "{file}");
    }
}

#[test]
fn a_module_that_has_become_another_one_is_checked_again() {
    let shapes = "module shapes;
#include \"shapes.h\"
import numbers;
public int idle(int x) { int unset; return GIVEN(unset) + number(x); }
";
    let header = "#if LEVEL > 1\n#define GIVEN(x) 1\n#else\n#define GIVEN(x) x\n#endif\n";
    let mut host = Host::new(&[
        ("main.slang", &main("shapes", "1")),
        ("shapes.slang", shapes),
        ("shapes.h", header),
        (
            "numbers.slang",
            "module numbers;\npublic int number(int x) { return x; }\n",
        ),
    ]);
    let (one, two) = (
        with(shader("main.slang"), "LEVEL", "1"),
        with(shader("main.slang"), "LEVEL", "2"),
    );
    assert_eq!(host.told(&one), ["E41016"]);
    assert_eq!(host.told(&two), [""; 0]);
    assert_eq!(host.told(&one), ["E41016"]);
    // The text of the module itself stays the same.
    host.set("shapes.h", "#define GIVEN(x) 1\n");
    assert_eq!(host.told(&one), [""; 0]);
    host.set("shapes.h", header);
    host.set(
        "numbers.slang",
        "module numbers;\npublic float number(float x) { return x; }\n",
    );
    assert_eq!(host.told(&two), ["E30081"]);
    host.set("numbers.slang", "module numbers;\n");
    assert!(host.told(&two).contains(&"E30015".into()));
}

#[test]
fn mistakes_beside_known_modules_are_told_in_full() {
    let noise = "module noise;
public float first(float x) { float unset; return unset + x; }
public float last(int x, int y) { return x; }
";
    let right = main("noise", "first(1)");
    let mut host = Host::new(&[("noise.slang", noise), ("main.slang", &right)]);
    let request = shader("main.slang");
    // The messages list the functions with this name, and where they are.
    for call in ["first(b)", "first(1, 2)", "last(1)", "nothing(1)"] {
        assert_eq!(host.ask(&request).status, Status::Ok);
        host.set("main.slang", &main("noise", call));
        assert_eq!(host.ask(&request).status, Status::Failed, "{call}");
        host.set("main.slang", &right);
    }
}

#[test]
fn a_known_module_still_says_what_its_functions_need() {
    let late = "module late;
[require(hlsl, sm_6_6)] public float recent(float x) { return x; }
public float simple(float x) { return x; }
public float through(float x) { return recent(x) + 1; }
";
    let mut host = Host::new(&[
        ("late.slang", late),
        ("one.slang", &main("late", "simple(1)")),
        ("two.slang", &main("late", "through(1)")),
    ]);
    let request = |file| {
        let mut r = shader(file);
        let platform = Platform {
            version: (6, 0),
            ..Platform::new(Lang::Hlsl)
        };
        r.targets[0] = Target::Code(CodeTarget::new(platform));
        r
    };
    assert_eq!(host.told(&request("one.slang")), [""; 0]);
    assert_eq!(host.told(&request("two.slang")), ["E41013"]);
}

/// A function writes to what an accessor gives, and an accessor says that this is a part of a fixed value.
#[test]
fn a_known_module_can_become_wrong_beside_another_one() {
    let holds = "public interface IHold { property float part { ref; } }\n";
    let fill = "public void fill<T : IHold>(T t) { const T fixed = t; fixed.part = 1; }\n";
    let cell = "module cell;
__exported import hold;
public struct Cell : IHold { public float x; public property float part { ref { return x; } } }
";
    // The write is in the known module.
    let mut host = Host::new(&[
        ("hold.slang", &format!("module hold;\n{holds}{fill}")),
        ("cell.slang", cell),
        ("one.slang", &main("hold", "1")),
        ("two.slang", &main("cell", "1")),
    ]);
    for _ in 0..2 {
        assert_eq!(host.told(&shader("one.slang")), [""; 0]);
        assert!(host.told(&shader("two.slang")).contains(&"E30011".into()));
    }
    // The accessor is in the known module.
    let mut host = Host::new(&[
        ("hold.slang", &format!("module hold;\n{holds}")),
        ("cell.slang", cell),
        ("one.slang", &main("cell", "1")),
        ("two.slang", &format!("{}{fill}", main("cell", "1"))),
    ]);
    assert_eq!(host.told(&shader("one.slang")), [""; 0]);
    assert_eq!(host.told(&shader("two.slang")), ["E30011"]);
}

/// Every run of a shader has its own copy of a parameter that some function changes, also where the shader reads it before that function runs.
#[test]
fn a_known_module_still_changes_its_parameters() {
    let level = "float level;
RWStructuredBuffer<float> b;
void raise() { level += 1; }
[numthreads(1, 1, 1)] void run() { b[0] = level; raise(); b[1] = level; }
";
    let mut host = Host::new(&[("level.hlsl", level)]);
    for name in ["ONCE", "TWICE"] {
        let mut r = with(shader("level.hlsl"), name, "1");
        r.dialect.mutable_parameters = true;
        assert_eq!(host.told(&r), ["E39019"]);
    }
}

/// What the check has said about these is not said in other words when a program uses them.
#[test]
fn what_is_known_about_a_variable_is_told_once() {
    let looks = "module looks;
static Texture2D<float4> picture;
public float look() { return picture.Load(int3(0, 0, 0)).x; }
";
    let shifts = "module shifts;
public static const int SHIFTED = 1 << 40;
";
    let mut host = Host::new(&[
        ("looks.slang", looks),
        ("shifts.slang", shifts),
        ("one.slang", &main("looks", "1")),
        ("two.slang", &main("looks", "look()")),
        ("three.slang", &main("shifts", "1")),
        ("four.slang", &main("shifts", "SHIFTED")),
    ]);
    for file in ["one.slang", "two.slang"] {
        let told = host.told(&shader(file));
        let count = told.iter().filter(|c| *c == "E41017").count();
        assert_eq!(count, 1, "{file} {told:?}");
    }
    for file in ["three.slang", "four.slang"] {
        assert_eq!(host.told(&shader(file)), ["E30005"], "{file}");
    }
}

/// Two modules say in different ways how a type of a third one conforms to an interface. The program uses what the last one says, also in the first one.
#[test]
fn another_module_can_change_what_a_known_one_means() {
    let base = "module base;
public interface IValue { associatedtype Value; Value value(); }
public struct Thing { public int x; }
public T.Value ask<T : IValue>(T t) { return t.value(); }
";
    let gives = |name: &str, ty: &str| {
        format!(
            "module {name};
import base;
public extension Thing : IValue {{ public typealias Value = {ty}; public Value value() {{ return {ty}(1.5); }} }}
public int ask_{name}() {{ Thing t = {{ 3 }}; return ask(t); }}
"
        )
    };
    let mut host = Host::new(&[
        ("base.slang", base),
        ("left.slang", &gives("left", "int")),
        ("right.slang", &gives("right", "float")),
        ("alone.slang", &main("left", "ask_left()")),
        ("one.slang", &main("left right", "ask_left() + ask_right()")),
        ("two.slang", &main("right left", "ask_left() + ask_right()")),
        ("three.slang", &main("left right", "1")),
        ("wrong.slang", &main("left right", "ask_left() + missing")),
    ]);
    for _ in 0..2 {
        assert_eq!(host.told(&shader("alone.slang")), [""; 0]);
        assert_eq!(host.told(&shader("one.slang")), ["E30081", "E30081"]);
        assert_eq!(host.told(&shader("two.slang")), [""; 0]);
        assert_eq!(host.told(&shader("three.slang")), ["E30081", "E30081"]);
        assert_eq!(host.told(&shader("alone.slang")), [""; 0]);
        let told = host.told(&shader("wrong.slang"));
        assert_eq!(told, ["E30015", "E30081", "E30081"]);
    }
}

/// A module can give a derivative to a function of another one. Those that come later see it, also when they do not import it.
#[test]
fn a_known_module_uses_the_derivatives_of_the_program() {
    let user = "module user;
import base;
public float slope(float x) { return fwd_diff(smooth)(diffPair(x, 1.0)).d; }
public float idle(float x) { return fwd_diff(smooth)(diffPair(x, 1.0)).d; }
";
    let gives = |access: &str| {
        format!(
            "module gives;
import base;
[ForwardDerivativeOf(smooth)] {access} DifferentialPair<float> other(DifferentialPair<float> x) {{ return diffPair(x.p, 7.0); }}
"
        )
    };
    let mut host = Host::new(&[
        (
            "base.slang",
            "module base;\n[Differentiable] public float smooth(float x) { return x * x; }\n",
        ),
        ("user.slang", user),
        ("gives.slang", &gives("public")),
        ("plain.slang", &main("user", "slope(1.5)")),
        ("first.slang", &main("gives user", "slope(1.5)")),
        ("last.slang", &main("user gives", "slope(1.5)")),
        ("unused.slang", &main("gives user", "1")),
    ]);
    for _ in 0..2 {
        for file in ["plain.slang", "first.slang", "last.slang"] {
            assert_eq!(host.told(&shader(file)), [""; 0], "{file}");
        }
    }
    // The derivative is there, but `user` may not use it.
    host.set("gives.slang", &gives("internal"));
    assert_eq!(host.told(&shader("plain.slang")), [""; 0]);
    let told = host.told(&shader("unused.slang"));
    assert!(told.contains(&"E30600".into()), "{told:?}");
    // Here `user` is only right with it.
    host.set("gives.slang", &gives("public"));
    host.set(
        "base.slang",
        "module base;\npublic float smooth(float x) { return x * x; }\n",
    );
    host.set(
        "user.slang",
        "module user;
import base;
public float slope(float x) { return 1; }
[ForwardDifferentiable] float idle(float x) { return smooth(x); }
",
    );
    for _ in 0..2 {
        assert_eq!(host.told(&shader("first.slang")), [""; 0]);
        let told = host.told(&shader("plain.slang"));
        assert!(told.contains(&"E41022".into()), "{told:?}");
    }
}

/// Compares what this machine knows with what one with other addresses knows, because a host can give it to both.
///
/// `tools/check.py` runs these tests here and then in WebAssembly. The first run leaves a file for the second one.
fn compare_machines(own: &[u8]) {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    let name = "checks-of-64-bits";
    if cfg!(target_pointer_width = "64") {
        return std::fs::write(folder.join(name), own).unwrap();
    }
    // Cargo gives each target a folder in that of the machine itself.
    let made = folder.ancestors().nth(2).unwrap().join("tmp").join(name);
    let other = std::fs::read(made).expect("the tests have to run without `--target` first");
    assert!(own == other, "the machines know different things");
}

/// All programs of the tests that have modules, one after another. Several of them have files with the same name.
#[test]
fn programs_of_one_session_do_not_know_of_each_other() {
    let tests = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let runs = tests.join("programs");
    let mut host = Host::new(&[]);
    let mut count = 0;
    for folder in [&runs, &tests.join("messages")] {
        let files = std::fs::read_dir(folder).unwrap();
        let mut mains: Vec<_> = files.map(|f| f.unwrap().path()).collect();
        mains.retain(|p| p.is_dir());
        mains.sort();
        let mains = mains.iter().map(|p| p.with_extension("slang"));
        for main in mains.filter(|p| p.exists()) {
            let files = sources(&main);
            host.files.clear();
            for (path, text) in &files {
                host.set(path, text);
            }
            let mut request = match main.starts_with(&runs) {
                true => request_to_run(&files[0].0),
                false => request(&files[0].0),
            };
            // Only what is known about modules lives longer than the macros of a request.
            for name in ["ONCE", "TWICE"] {
                request.defines = List::from([(text(name), text("1"))]);
                host.ask(&request);
                count += 1;
            }
            // A call can end in the middle of a module.
            request.defines = List::new();
            let (answer, _) = in_pieces(&mut host.session, &request, 500);
            host.compare(&request, &answer);
        }
    }
    assert!(count > 20, "{count}");
    let known = host.session.checks();
    assert!(known.len() > 1000, "{}", known.len());
    compare_machines(&known);
}
