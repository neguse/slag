//! Decides which lines are not run, and why.
//!
//! The rules follow the lists of `docs/scope.md`. Each id is explained in the table of reasons next to the ledger.

use crate::directive::Kind;
use crate::ledger::State;
use crate::work::Test;

/// Targets that slag does not write, with the reason.
const TARGETS: [(&str, &[&str]); 7] = [
    (
        "out-cuda",
        &[
            "cuda",
            "cu",
            "cuh",
            "ptx",
            "torch",
            "torch-binding",
            "pytorch",
        ],
    ),
    (
        "out-cpp",
        &[
            "c",
            "cpp",
            "hpp",
            "c++",
            "cxx",
            "h",
            "host-cpp",
            "host-hpp",
            "torch-cpp",
            "exe",
            "executable",
            "sharedlib",
            "sharedlibrary",
            "dll",
            "shader-sharedlib",
            "shader-sharedlibrary",
            "shader-dll",
            "host-callable",
            "callable",
            "shader-host-callable",
            "host-host-callable",
            "host-object",
            "object-code",
            "shader-object-code",
            "host-object-code",
        ],
    ),
    (
        "out-llvm",
        &[
            "llvm-ir",
            "llvm-shader-ir",
            "llvm-host-ir",
            "host-llvm-ir",
            "shader-llvm-ir",
        ],
    ),
    ("out-dxbc", &["dxbc", "dxbc-asm", "dxbc-assembly"]),
    ("out-metallib", &["metallib", "metallib-asm"]),
    (
        "out-tint",
        &["wgsl-spirv", "wgsl-spirv-asm", "wgsl-spirv-assembly"],
    ),
    ("out-vm", &["slangvm", "slang-vm"]),
];

/// Options that ask for something outside the scope, with the reason. A trailing `*` accepts any ending.
const OPTIONS: [(&str, &[&str]); 5] = [
    (
        "out-ir",
        &[
            "-dump-ir*",
            "-dump-module",
            "-dump-intermediates*",
            "-dump-ast",
            "-disasm",
        ],
    ),
    (
        "out-coverage",
        &["-trace-*coverage", "-coverage*", "-trace-coverage*"],
    ),
    (
        "out-module",
        &[
            "-r",
            "-get-module-info",
            "-get-supported-module-versions",
            "-load-core-module",
            "-save-core-module*",
            "-save-glsl-module*",
            "*.slang-module",
            "*.slang-lib",
            "*.zip",
        ],
    ),
    ("out-pass-through", &["-pass-through"]),
    ("out-nvapi", &["-nvapi-slot"]),
];

/// A namespace that upstream's modules have only in builds for its developers. The released binary does not know it either.
const DEVELOPER_NAMESPACE: &str = "neural_unittest";

fn matches(pattern: &str, arg: &str) -> bool {
    match pattern.split_once('*') {
        Some((start, end)) => {
            arg.len() >= start.len() + end.len() && arg.starts_with(start) && arg.ends_with(end)
        }
        None => pattern == arg,
    }
}

/// Returns the state of a line that no subject runs.
pub fn not_run(test: &Test) -> Option<(State, &'static str)> {
    if test.directive.is_ignored {
        return Some((State::OutOfScope, "upstream-ignored"));
    }
    // This file checks how `render-test` itself reports a bad `TEST_INPUT` line.
    if test.path == "tests/render/update-failure-propagates.slang" {
        return Some((State::OutOfScope, "out-host"));
    }
    let command = test.directive.command.as_str();
    match test.kind {
        Kind::Other => match command {
            "SIMPLE" | "SIMPLE_LINE" | "SPVDB_DEBUGGER" => None,
            "PERFORMANCE_PROFILE" => Some((State::OutOfScope, "out-performance")),
            "DISPATCHER" => Some((State::OutOfScope, "out-host")),
            "EXECUTABLE" => Some((State::OutOfScope, "out-host")),
            _ if command.starts_with("CPP_COMPILER") => Some((State::OutOfScope, "out-host")),
            _ => Some((State::OutOfScope, "out-compare")),
        },
        _ => None,
    }
}

/// Returns why slag is not judged by a line.
pub fn out_of_slag(test: &Test, source: &str) -> Option<&'static str> {
    if let Some((State::OutOfScope, reason)) = not_run(test) {
        return Some(reason);
    }
    let directive = &test.directive;
    if directive.is_compute() {
        let targets = directive.compute_targets();
        if targets
            .iter()
            .all(|target| matches!(*target, "cuda" | "llvm"))
        {
            return Some(if targets.contains("cuda") {
                "out-cuda"
            } else {
                "out-llvm"
            });
        }
    }
    let targets = directive.arg_values("-target");
    let reason_of = |target: &str| {
        let row = TARGETS.iter().find(|(_, names)| names.contains(&target));
        row.map(|(reason, _)| *reason)
    };
    // A line that also writes a target of slag stays in the scope.
    if let Some(reason) = targets.first().and_then(|target| reason_of(target))
        && targets.iter().all(|target| reason_of(target).is_some())
    {
        return Some(reason);
    }
    for (reason, patterns) in OPTIONS {
        // Diagnostics stay comparable when the line also prints the internal form.
        if reason == "out-ir" && !matches!(test.kind, Kind::Text | Kind::Console) {
            continue;
        }
        if directive
            .args
            .iter()
            .any(|arg| patterns.iter().any(|pattern| matches(pattern, arg)))
        {
            return Some(reason);
        }
    }
    if source.contains(DEVELOPER_NAMESPACE) {
        return Some("out-developer");
    }
    let selects_202c =
        |line: &str| line.trim_start().starts_with("#language") && line.contains("202c");
    let by_option = directive
        .args
        .iter()
        .any(|arg| arg.to_ascii_lowercase().contains("202c"));
    (by_option || source.lines().any(selects_202c)).then_some("out-202c")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::directive;

    fn reason(line: &str, source: &str) -> Option<&'static str> {
        let directive = directive::parse("a.slang", line).unwrap().remove(0);
        let test = Test {
            kind: directive.kind(false),
            path: "a.slang".into(),
            directive,
            hash: String::new(),
        };
        out_of_slag(&test, source)
    }

    #[test]
    fn excludes_targets_only_when_no_other_is_left() {
        assert_eq!(
            reason("//TEST:SIMPLE(filecheck=C):-target cuda", ""),
            Some("out-cuda")
        );
        assert_eq!(
            reason("//TEST:SIMPLE(filecheck=C):-target cuda -target hlsl", ""),
            None
        );
        assert_eq!(
            reason("//TEST:COMPARE_COMPUTE(targets=cuda+llvm):", ""),
            Some("out-cuda")
        );
        assert_eq!(reason("//TEST:COMPARE_COMPUTE(targets=cuda+vk):", ""), None);
        assert_eq!(
            reason("//TEST:SIMPLE(filecheck=C):-target wgsl-spirv-asm", ""),
            Some("out-tint")
        );
        assert_eq!(reason("//TEST:SIMPLE:-target slangvm", ""), Some("out-vm"));
        assert_eq!(reason("//TEST:SIMPLE(filecheck=C):-target wgsl", ""), None);
    }

    #[test]
    fn excludes_what_no_released_version_promises() {
        assert_eq!(
            reason("//TEST:SIMPLE(filecheck=C):-dump-ir -target hlsl", ""),
            Some("out-ir")
        );
        assert_eq!(
            reason("//TEST:SIMPLE(diag=C):-dump-ir -target hlsl", ""),
            None
        );
        assert_eq!(
            reason("//TEST:INTERPRET(filecheck=C):-disasm", ""),
            Some("out-ir")
        );
        for line in [
            "//TEST:SIMPLE(filecheck=C):-r b.slang-module -target hlsl",
            "//TEST:SIMPLE(diag=C):-target hlsl b.slang-module",
            "//TEST:SIMPLE:-o b.slang-lib",
            "//TEST:COMPILE: -save-core-module-bin-source b.actual",
            "//TEST:COMPARE_COMPUTE(targets=all):-xslang -r -xslang b.slang-module",
        ] {
            assert_eq!(reason(line, ""), Some("out-module"), "{line}");
        }
        assert_eq!(
            reason("//TEST:SIMPLE(filecheck=C):-trace-function-coverage", ""),
            Some("out-coverage")
        );
        assert_eq!(
            reason("//TEST:SIMPLE(filecheck=C):-std 202c", ""),
            Some("out-202c")
        );
        assert_eq!(
            reason("//TEST:SIMPLE:", "#language slang 202c\n"),
            Some("out-202c")
        );
        assert_eq!(
            reason("//TEST:SIMPLE:", "int a = neural_unittest.count();\n"),
            Some("out-developer")
        );
    }

    #[test]
    fn names_lines_that_no_subject_runs() {
        assert_eq!(reason("//TEST:COMPARE_HLSL:", ""), Some("out-compare"));
        assert_eq!(reason("//TEST:LANG_SERVER:", ""), None);
        assert_eq!(
            reason("//TEST:SIMPLE:\n//TEST_IGNORE_FILE", ""),
            Some("upstream-ignored")
        );
    }
}
