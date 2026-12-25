//! What the options of `slagc` do that are not about code.

mod common;

use common::{Done, folder, slagc};
use slag_cli::options::{GROUPS, Use};
use std::path::Path;

const SHADER: &str = "RWStructuredBuffer<int> b;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main() { b[0] = 7; }
";
const WRONG: &str = "void f(int a) {}
[shader(\"compute\")] [numthreads(1, 1, 1)] void main()
{
    f(true, 1);
    int a = b;
}
";

fn words(line: &str) -> Vec<&str> {
    line.split(' ').filter(|w| !w.is_empty()).collect()
}
fn run(dir: &Path, line: &str) -> Done {
    slagc(&dir.to_path_buf(), &words(line))
}

#[test]
fn questions_are_answered_and_the_compilation_goes_on() {
    let dir = folder("questions", &[("a.slang", SHADER)]);
    let version = run(&dir, "-v");
    assert_eq!((version.code, version.out.as_str()), (0, ""));
    assert!(version.err.starts_with("slag-") && !version.err.contains(' '));
    let both = run(
        &dir,
        "a.slang -target hlsl -dump-warning-diagnostics -get-fxc-path",
    );
    assert_eq!(both.code, 0);
    assert!(both.err.contains("\n41010 : missing-return\n"));
    assert!(both.err.contains("fxc path: "));
    assert!(both.out.contains("void main("));
}

#[test]
fn help_has_every_option_and_can_be_about_one_group() {
    let dir = folder("help", &[]);
    let all = run(&dir, "-h");
    assert_eq!((all.code, all.err.as_str()), (0, ""));
    for o in GROUPS.iter().flat_map(|g| g.options) {
        assert!(all.out.contains(o.names[0].trim_end_matches("...")));
        // An option without an effect says why, so that nobody waits for one.
        match o.usage {
            Use::Followed => assert!(all.out.contains(o.about)),
            Use::Idle(why) | Use::Refused(why) => assert!(all.out.contains(why)),
        }
    }
    let one = run(&dir, "-h repro");
    assert!(one.out.contains("-load-repro") && !one.out.contains("-target"));
    let none = run(&dir, "-h nothing");
    assert_eq!(none.code, 1);
    assert!(none.err.contains("E00063"));
}

#[test]
fn a_wrong_command_line_has_the_numbers_of_upstream() {
    let dir = folder("wrong", &[("a.slang", SHADER)]);
    for (line, number) in [
        ("-bogus", "E00017"),
        ("-O9", "E00062"),
        ("-gfoo", "E00062"),
        ("-target bogus", "E00013"),
        ("-lang bogus", "E00019"),
        ("-lang cuda", "S0001"),
        ("-target cuda", "S0001"),
        ("-std 1999", "E15207"),
        ("-file-system bogus", "E00062"),
        ("-line-directive-mode bogus", "E00062"),
        ("-diagnostic-format bogus", "E00062"),
        ("-source-embed-language hlsl", "E00051"),
        ("-default-downstream-compiler bogus dxc", "E00019"),
        ("-default-downstream-compiler hlsl bogus", "E00016"),
        ("-warnings-disable bogus", "E31111"),
        ("-notes-disable 39999", "E31111"),
        ("-stage vertex -profile cs_6_0", "E00031"),
        ("-depfile a -depfile b", "E00082"),
        (
            "-skip-spirv-validation -validate-with-downstream-compiler",
            "E00136",
        ),
        ("-dump-ast", "S0001"),
        ("-r b.slang-module", "S0001"),
        ("-o a.slang-module", "S0001"),
        ("-o a.zip", "S0001"),
        ("b.slang-module", "S0001"),
        ("-separate-debug-info-output a.dbg.spv", "E00110"),
        ("-target spirv -separate-debug-info", "E00109"),
        ("-target spirv -debug-info-include-source", "E57007"),
        ("-conformance Thing", "E00071"),
    ] {
        let done = run(&dir, &format!("a.slang -target hlsl {line}"));
        assert!(done.err.contains(number), "{line}: {}", done.err);
        let code = match number {
            "S0001" => 77,
            // `slangc` finds these only after it has compiled the program.
            "E00071" | "E00109" | "E00110" => 2,
            _ => 1,
        };
        assert_eq!((done.code, done.out.as_str()), (code, ""), "{line}");
    }
}

#[test]
fn the_name_of_the_output_says_what_to_write() {
    let dir = folder("inferred", &[("a.slang", SHADER)]);
    for (path, number) in [
        ("a.xyz", "E00060"),
        ("spirv", "E00060"),
        ("v1.2/hlsl", "E00060"),
        ("a.cpp", "S0001"),
    ] {
        let done = run(
            &dir,
            &format!("a.slang -entry main -stage compute -o {path}"),
        );
        assert!(done.err.contains(number), "{path}: {}", done.err);
    }
    let done = run(&dir, "a.slang -entry main -stage compute -o ./b.hlsl");
    assert_eq!(done.code, 0, "{}", done.err);
    assert!(std::fs::read_to_string(dir.join("b.hlsl")).is_ok());
}

#[test]
fn options_that_do_not_agree_have_the_numbers_of_upstream() {
    let two = "[shader(\"compute\")] [numthreads(1, 1, 1)] void a() {}
[shader(\"compute\")] [numthreads(1, 1, 1)] void b() {}
";
    let files = [
        ("a.slang", SHADER),
        ("two.slang", two),
        ("none.slang", "void f() {}\n"),
    ];
    let dir = folder("disagree", &files);
    for (line, number) in [
        ("a.car", "E00012"),
        ("a", "E00012"),
        ("a.cu", "S0001"),
        ("a.slang -entry main -stage compute -stage vertex", "E00031"),
        ("a.slang -target hlsl -target metal -target hlsl", "E00050"),
        (
            "a.slang -target hlsl -profile sm_6_0 -profile sm_5_0",
            "E00041",
        ),
        ("a.slang -profile sm_6_0 -profile glsl_450", "E00042"),
        ("a.slang -profile spirv_1_3", "E00042"),
        (
            "a.slang -profile sm_6_0 -target hlsl -target metal",
            "E00043",
        ),
        ("a.slang -fp-mode precise", "E00044"),
        (
            "a.slang -fp-mode precise -target hlsl -target metal",
            "E00045",
        ),
        // What is wrong with the files is said before what slag does not write.
        (
            "a.slang -target dxbc -target spirv -o a.dxbc -o b.xyz",
            "E00060",
        ),
        ("a.slang -target dxbc -target spirv -o a.hlsl", "E00061"),
        ("two.slang -entry a -entry b -o a.dxbc", "E00070"),
        ("two.slang -entry a -entry b -o a.glsl", "E00070"),
        // Only the source tells how many entry points these have.
        ("two.slang -o a.glsl", "E00070"),
        ("none.slang -o a.glsl", "E00070"),
        ("two.slang -entry a -o a.spv -o a.spv", "E00080"),
        ("two.slang -target cuda -o a.cu -o b.cu", "E00081"),
        (
            "two.slang -entry a -entry b -o a.spv -o b.spv -o c.spv",
            "E00081",
        ),
        ("a.slang -target dxbc -o a.dxbc", "S0001"),
    ] {
        let done = run(&dir, line);
        assert!(done.err.contains(number), "{line}: {}", done.err);
        let code = if number == "S0001" { 77 } else { 1 };
        assert_eq!((done.code, done.out.as_str()), (code, ""), "{line}");
    }
    for (line, number) in [
        (
            "a.slang -target hlsl -entry main -stage compute -stage compute",
            "warning[E00030]",
        ),
        (
            "a.slang -target hlsl -profile sm_6_0 -profile sm_6_0",
            "warning[E00040]",
        ),
        ("none.slang -target metal -o a.metal", "warning[E57004]"),
    ] {
        let done = run(&dir, line);
        assert!(done.err.starts_with(number), "{line}: {}", done.err);
        assert_eq!(done.code, 0, "{line}");
    }
    let printed = run(&dir, "a.slang -target spirv -separate-debug-info -o -");
    assert!(printed.err.contains("E00109"), "{}", printed.err);
    let nothing = run(&dir, "a.slang -reflection-json a.json");
    assert!(nothing.err.contains("E52009"), "{}", nothing.err);
    assert_eq!(nothing.code, 2);
}

#[test]
fn every_file_goes_to_the_target_of_its_ending() {
    let two = "[shader(\"compute\")] [numthreads(1, 1, 1)] void a() {}
[shader(\"compute\")] [numthreads(1, 1, 1)] void b() {}
";
    let dir = folder("endings", &[("two.slang", two)]);
    let done = run(
        &dir,
        "two.slang -target hlsl -target metal -entry a -o a.metal -o a.hlsl -entry b -o b.hlsl -o b.metal",
    );
    assert_eq!((done.code, done.out.as_str()), (0, ""), "{}", done.err);
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();
    for (path, holds) in [
        ("a.metal", "[[kernel]] void a("),
        ("b.metal", "[[kernel]] void b("),
        ("a.hlsl", "\nvoid a("),
        ("b.hlsl", "\nvoid b("),
    ] {
        assert!(read(path).contains(holds), "{path}: {}", read(path));
    }
}

#[test]
fn the_files_of_a_module_choose_one_language() {
    let dir = folder(
        "chosen_twice",
        &[
            ("a.slang", "#language slang 2025\nstruct A {}\n"),
            ("b.slang", "#language slang 2026\nstruct B {}\n"),
            ("c.slang", "#version 450\nstruct C {};\n"),
            ("d.slang", "#language slang 2025\nstruct D {}\n"),
        ],
    );
    let other_version = run(&dir, "a.slang b.slang");
    assert_eq!(other_version.code, 2);
    let place = "error[E00126]: this line chooses version 2026 of Slang";
    assert!(other_version.err.contains(place), "{}", other_version.err);
    let other_language = run(&dir, "a.slang c.slang -Wno-120");
    let place = "error[E00121]: this line chooses GLSL";
    assert!(other_language.err.contains(place), "{}", other_language.err);
    assert_eq!(run(&dir, "a.slang d.slang").code, 0);
}

/// Something in the form that the help gives for the value of an option.
fn example(value: &str) -> &str {
    let word = value.split_whitespace().next().unwrap_or("");
    match word.trim_matches(['<', '>', '[', ']']) {
        "n" | "set" | "bytes" => "1",
        "id" | "all|<id>[,<id>...]" | "id>[,<id>...]" => "all",
        _ => "x",
    }
}

#[test]
fn every_option_is_known_to_the_parser() {
    let dir = folder("known", &[]);
    for o in GROUPS.iter().flat_map(|g| g.options) {
        for name in o.names.iter().filter(|n| !n.contains('<')) {
            let mut line = vec![name.trim_end_matches("...")];
            line.extend(o.values.split_whitespace().map(example));
            let done = slagc(&dir, &line);
            let is_missing = done.err.contains("is not supported yet");
            assert!(!is_missing, "{line:?}: {}", done.err);
            let is_refused = done.err.contains("slag does not take");
            assert_eq!(
                is_refused,
                matches!(o.usage, Use::Refused(_)),
                "{line:?}: {}",
                done.err
            );
        }
    }
}

#[test]
fn the_document_has_every_option() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/options.md");
    let document = std::fs::read_to_string(path).unwrap();
    // The three tables have the three ways in which an option can be used.
    let [taken, idle, refused] = [
        "## 従うオプション",
        "## 効果のないオプション",
        "## 断るオプション",
    ]
    .map(|title| {
        let (_, rest) = document.split_once(title).expect(title);
        rest.split("\n## ").next().unwrap()
    });
    // The last column has the names of the interface for C.
    let header = concat!(env!("CARGO_MANIFEST_DIR"), "/../slag-capi/include/slag.h");
    let header = std::fs::read_to_string(header).unwrap();
    let is_part = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let known: Vec<&str> = header.split(|c| !is_part(c)).collect();
    for row in taken.lines().filter(|l| l.starts_with("| `")) {
        let last = row.trim_end_matches(" |").rsplit("| ").next().unwrap();
        for name in last
            .split(['`', '、', '.'])
            .filter(|n| n.starts_with(is_part))
        {
            assert!(known.contains(&name), "{name}: {row}");
        }
    }
    for o in GROUPS.iter().flat_map(|g| g.options) {
        let part = match o.usage {
            Use::Followed => taken,
            Use::Idle(_) => idle,
            Use::Refused(_) => refused,
        };
        for name in o.names {
            let name = name.trim_end_matches("...");
            let is_there = [
                format!("`{name}`"),
                format!("`{name}<"),
                format!("`{name} "),
            ];
            assert!(
                is_there.iter().any(|n| part.contains(n)),
                "{name} is not in its table"
            );
        }
    }
}

#[test]
fn options_about_the_language_reach_the_compiler() {
    let source = "uniform float level;
enum Color { Red, Green };
struct S { int x; void set() { x = Green; } };
Texture2D picture < string name = \"wood\"; >;
RWStructuredBuffer<float> o;
cbuffer Data { float more; };
[shader(\"compute\")] [numthreads(1, 1, 1)] void main() { S s; s.set(); level += Data.more; o[0] = level + s.x; }
";
    let dir = folder("dialect", &[("a.hlsl", source)]);
    let all = "-Gec -unscoped-enum -fhlsl-methods-mutating-by-default -enable-effect-annotations -no-mangle";
    let done = run(&dir, &format!("a.hlsl -target hlsl {all}"));
    assert_eq!(done.code, 0, "{}", done.err);
    for option in all.split(' ') {
        let rest = all.replace(option, "");
        let done = run(&dir, &format!("a.hlsl -target hlsl {rest}"));
        assert_eq!(done.code, 2, "without {option}");
    }
}

#[test]
fn options_that_do_something_else_than_they_seem_to_are_warned_about() {
    let dir = folder("surprises", &[("a.slang", SHADER)]);
    for (line, number) in [
        ("-msvc-style-bitfield-packing", "E00134"),
        ("-g -obfuscate", "S0901"),
    ] {
        let done = run(&dir, &format!("a.slang -target hlsl {line}"));
        assert_eq!(done.code, 0, "{}", done.err);
        let start = format!("warning[{number}]: ");
        assert!(done.err.starts_with(&start), "{line}: {}", done.err);
        assert_eq!(done.err.matches(&start).count(), 1, "{line}");
    }
}

#[test]
fn debug_information_can_go_into_a_file_of_its_own() {
    let dir = folder("debug", &[("a.slang", SHADER)]);
    let spirv = "a.slang -target spirv -g -separate-debug-info";
    let done = run(&dir, &format!("{spirv} -o a.spv"));
    assert_eq!((done.code, done.err.as_str()), (0, ""));
    let [code, described] = ["a.spv", "a.dbg.spv"].map(|f| std::fs::read(dir.join(f)).unwrap());
    let says = |bytes: &[u8]| bytes.windows(10).any(|w| w == b"numthreads");
    assert!(!says(&code) && says(&described));
    let done = run(
        &dir,
        &format!("{spirv} -o a.spv -separate-debug-info-output b.spv"),
    );
    assert_eq!(done.code, 0, "{}", done.err);
    assert_eq!(std::fs::read(dir.join("b.spv")).unwrap(), described);
}

#[test]
fn messages_have_the_form_that_the_command_line_asks_for() {
    let dir = folder("messages", &[("a.slang", WRONG)]);
    let page = run(&dir, "a.slang -target hlsl");
    assert!(page.err.contains("error[E30015]") && page.err.contains(" --> a.slang:5:13"));
    let vs = run(
        &dir,
        "a.slang -target hlsl -diagnostic-color always -diagnostic-format vs",
    );
    assert_eq!(vs.code, 2);
    assert!(vs.err.contains("a.slang(5,13): error E30015: "));
    assert!(vs.err.contains("\n    5 |     int a = b;\n"));
    assert!(!vs.err.contains('\x1b') && !vs.err.contains("error["));
    let colored = run(&dir, "a.slang -target hlsl -diagnostic-color always");
    assert!(colored.err.contains("\x1b[31merror\x1b[0m[E30015]"));
    // The option counts for mistakes on the command line, too.
    let bad = run(&dir, "-diagnostic-format vs -bogus");
    assert!(bad.err.starts_with("error E00017: "), "{}", bad.err);
}

#[test]
fn notes_and_warnings_can_be_turned_off_and_on() {
    let shader = "RWStructuredBuffer<int> o;
void f(int a) {} void f(float a, int b) {}
[shader(\"compute\")] [numthreads(1, 1, 1)] void main() { int x; o[0] = x; BAD }
";
    let dir = folder("notes", &[("a.slang", shader)]);
    let err = |line: &str| run(&dir, &format!("a.slang -target hlsl {line}")).err;
    assert!(err("-DBAD").contains("E41016"));
    assert!(!err("-DBAD -Wno-41016").contains("E41016"));
    assert!(err("-DBAD -Wno-41016 -W41016 -Wall").contains("E41016"));
    assert!(
        !err("-DBAD -Wusing-uninitialized-variable -warnings-disable 41016").contains("E41016")
    );
    let call = "-DBAD=f(\"x\",1,2);";
    assert!(err(call).contains("candidate: func f(int)"));
    let without = err(&format!("{call} -notes-disable overload-candidate"));
    assert!(without.contains("E39999") && !without.contains("candidate"));
}

#[test]
fn the_name_of_an_entry_point_can_be_suspicious() {
    let shader = "RWStructuredBuffer<int> o;
[numthreads(1, 1, 1)] void main<let N : int>() { o[0] = N; }
";
    let dir = folder("suspicious", &[("a.slang", shader)]);
    let line = |name: &str| format!("a.slang -target hlsl -stage compute -entry {name}");
    let done = run(&dir, &line("main<1.5>"));
    let what = "warning[E30081]: in the name 'main<1.5>' of the entry point: ";
    assert!(done.err.starts_with(what), "{}", done.err);
    assert_eq!(done.code, 0);
    let strict = line("main<1.5>") + " -warnings-as-errors all";
    assert_eq!(run(&dir, &strict).code, 2);
    assert_eq!(run(&dir, &line("main<1>")).err, "");
}

#[test]
fn the_files_of_a_compilation_can_be_listed() {
    let files = [
        (
            "a.slang",
            "#include \"in/b c.slangh\"\n#include \"d.slangh\"\nimport m;
            [shader(\"compute\")] [numthreads(1, 1, 1)] void main() {}\n",
        ),
        ("m.slang", "module m;\n"),
        ("d.slangh", ""),
    ];
    let dir = folder("listed", &files);
    std::fs::create_dir_all(dir.join("in")).unwrap();
    std::fs::write(dir.join("in/b c.slangh"), "#include \"../d.slangh\"\n").unwrap();
    let done = run(&dir, "a.slang -target hlsl -output-includes");
    let lines: Vec<&str> = done.err.lines().collect();
    assert_eq!(
        lines,
        [
            "note: include 'a.slang'",
            "note: include   'in/b c.slangh'",
            "note: include     'd.slangh'",
            "note: include   'd.slangh'",
            "note: include 'm.slang'",
        ]
    );
    let rows = "a.slang -target hlsl -output-includes -enable-machine-readable-diagnostics";
    let done = run(&dir, rows);
    let first = "E\tnote\t\t0\t0\t0\t0\tinclude 'a.slang'";
    assert_eq!(done.err.lines().next(), Some(first));
    let done = run(&dir, "a.slang -target spirv -o a.spv -depfile a.d");
    assert_eq!(done.code, 0, "{}", done.err);
    let rule = std::fs::read_to_string(dir.join("a.d")).unwrap();
    let whole = dir.canonicalize().unwrap();
    let whole = whole.to_str().unwrap().replace(' ', "\\ ");
    assert_eq!(
        rule,
        format!(
            "a.spv: {whole}/a.slang {whole}/in/b\\ c.slangh {whole}/d.slangh {whole}/m.slang\n"
        )
    );
    // Without a file the code is printed, and so is the rule for it.
    let done = run(&dir, "a.slang -target hlsl -depfile -");
    assert!(done.out.contains("\n-: "));
}

#[test]
fn code_can_be_an_array_for_a_program_in_c() {
    let dir = folder("array", &[("a.slang", SHADER)]);
    let done = run(
        &dir,
        "a.slang -target spirv -source-embed-style default -source-embed-name code -o a.spv",
    );
    assert_eq!(done.code, 0, "{}", done.err);
    let text = std::fs::read_to_string(dir.join("a.spv.h")).unwrap();
    assert!(text.starts_with("const uint32_t code[] = \n{\n    0x07230203, "));
    let text = run(&dir, "a.slang -target metal -source-embed-style text").out;
    assert!(text.starts_with("const char data[] = \n    \"#include <metal_stdlib>\\n\"\n"));
}

#[test]
fn the_preprocessor_can_work_alone() {
    let source = "#define F(a, b) a + b /* no */
#include \"nowhere.h\"
int   a = F(1,  2.5f); // tail
import missing; string s = \"x\\n\"; a<<=(;
";
    let files = [
        ("a.slang", source),
        ("nowhere.h", "#if 0\nx\n#else\ny\n#endif\n"),
        ("b.slang", "b"),
    ];
    let dir = folder("tokens", &files);
    // Nobody looks at what the tokens mean, or for what they import.
    let done = run(&dir, "a.slang b.slang -E");
    assert_eq!((done.code, done.err.as_str()), (0, ""));
    assert_eq!(
        done.out,
        "y int a = 1 + 2.5f ; import missing ; string s = \"x\\n\" ; a <<= ( ; \nb \n"
    );
    std::fs::write(dir.join("a.slang"), "a\n#error no\nb\n").unwrap();
    let done = run(&dir, "a.slang -E");
    assert_eq!((done.code, done.out.as_str()), (2, "a b \n"));
    assert!(done.err.contains("E15900"));
}

#[test]
fn a_module_can_be_named_and_code_printed_by_a_dash() {
    let dir = folder("named", &[("a.slang", SHADER)]);
    let done = run(&dir, "a.slang -module-name other -target hlsl -o -");
    assert_eq!(done.code, 0, "{}", done.err);
    assert!(done.out.contains("void main("));
    let done = run(&dir, "a.slang -target spirv -o nowhere/a.spv");
    assert_eq!(done.code, 2);
    assert!(done.err.contains("E00004"));
}

#[test]
fn the_source_can_come_from_the_standard_input() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let dir = folder("input", &[]);
    let mut child = Command::new(env!("CARGO_BIN_EXE_slagc"))
        .args(words("-lang slang -target hlsl -- -"))
        .current_dir(&dir)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(WRONG.as_bytes())
        .unwrap();
    let done = child.wait_with_output().unwrap();
    assert_eq!(done.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&done.stderr).contains(" --> <stdin>:5:13"));
}

/// Stands for the compilers that a computer may have.
#[cfg(unix)]
#[test]
fn the_compiler_for_the_target_can_look_at_the_code() {
    use std::os::unix::fs::PermissionsExt;
    let script =
        "#!/bin/sh\nfor f; do :; done\ngrep -q numthreads \"$f\" || { echo no threads; exit 1; }\n";
    let dir = folder("judged", &[("a.slang", SHADER), ("dxc", script)]);
    let program = dir.join("dxc");
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let judged = |line: &str| {
        let line = format!("a.slang -validate-with-downstream-compiler {line}");
        run(&dir, &line)
    };
    let good = judged("-target hlsl -dxc-path .");
    assert_eq!((good.code, good.err.as_str()), (0, ""));
    // DXIL is binary, so the program does not find what it looks for.
    std::fs::copy(&program, dir.join("dxv")).unwrap();
    let bad = judged("-target dxil -dxc-path .");
    assert_eq!(bad.code, 2);
    assert!(bad.err.contains("S0900") && bad.err.contains("no threads"));
    let missing = judged("-target hlsl -profile sm_5_0");
    assert_eq!(missing.code, 2);
    assert!(missing.err.contains("E00100") && missing.err.contains("-fxc-path"));
}
