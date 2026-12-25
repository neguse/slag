//! Judges the output of a finished command. Everything here is text in, verdict out.

use crate::diagnostics::{self, Expectation};
use crate::directive::Directive;
use crate::filecheck;
use crate::json::{self, Json};
use crate::process::{Exit, Output};
use crate::test_input::half_value;

/// The text of a failure, or nothing when the output is as expected.
pub type Judgement = Result<(), String>;

/// Puts the parts of an output together the way upstream's harness does, because the rules check this text.
pub fn harness_text(output: &Output) -> String {
    let code = match output.exit {
        Exit::Code(code) => code.to_string(),
        Exit::Signal(signal) => format!("signal {signal}"),
        Exit::Timeout => "timeout".into(),
    };
    let (stderr, stdout) = (output.stderr_text(), output.stdout_text());
    format!(
        "result code = {code}\nstandard error = {{\n{stderr}}}\nstandard output = {{\n{stdout}}}\n"
    )
}

/// Drops the source text that SPIR-V debug information embeds, so that a rule cannot match itself there.
pub fn drop_embedded_source(text: &str) -> String {
    let ids: Vec<&str> = text
        .lines()
        .filter(|line| line.contains(" DebugSource "))
        .filter_map(|line| line.split_whitespace().next_back())
        .collect();
    let mut result = String::with_capacity(text.len());
    let mut lines = text.split_inclusive('\n');
    while let Some(line) = lines.next() {
        let is_source = line
            .trim_start()
            .split_once(" = OpString \"")
            .is_some_and(|(id, _)| ids.contains(&id.trim_end()));
        let Some(quote) = line.find('"').filter(|_| is_source) else {
            result += line;
            continue;
        };
        result += &line[..=quote];
        result += "// slang-test removed the embedded source\n// Use `-preserve-embedded-source` to keep it explicitly\n\"\n";
        let mut content = &line[quote + 1..];
        while !ends_string(content) {
            match lines.next() {
                Some(next) => content = next,
                None => break,
            }
        }
    }
    result
}

fn ends_string(line: &str) -> bool {
    let Some(body) = line.trim_end_matches(['\n', '\r']).strip_suffix('"') else {
        return false;
    };
    let slashes = body.len() - body.trim_end_matches('\\').len();
    slashes.is_multiple_of(2)
}

/// Returns the downstream compiler that upstream could not load on this machine.
pub fn missing_tool(command: &str, output: &Output) -> Option<String> {
    // With `-embed-downstream-ir`, upstream ends without an error message when it has no DXC.
    let has_error = output.stderr_text().contains("error");
    if !has_error && output.exit == Exit::Code(2) && command.contains(" -target dxil") {
        return Some("dxc".into());
    }
    let marker = "failed to load downstream compiler '";
    [output.stderr_text(), output.stdout_text()]
        .iter()
        .find_map(|text| {
            let (_, rest) = text.split_once(marker)?;
            Some(rest.split_once('\'')?.0.to_string())
        })
}

/// Returns the program that slag was told to ask about its output and that is not on this machine.
///
/// The code has been written by then, but the line is about what that program says.
pub fn missing_judge(output: &Output) -> Option<String> {
    let text = output.stderr_text();
    let (_, rest) = text.split_once("error[E00100]: ")?;
    let (_, rest) = rest.lines().next()?.split_once(", because there is no '")?;
    Some(rest.split_once('\'')?.0.to_string())
}

/// Returns true if upstream stopped because of its own defect.
pub fn is_internal_error(output: &Output) -> bool {
    /// The exit code that upstream's tools reserve for this.
    const INTERNAL_ERROR: i32 = 3;
    let has_marker =
        |text: &str| text.contains("internal error[") || text.contains("\tinternal error\t");
    match output.exit {
        Exit::Code(code) => code == INTERNAL_ERROR || has_marker(&output.stderr_text()),
        _ => true,
    }
}

pub fn exit_code(directive: &Directive, output: &Output, default: i32) -> Judgement {
    let wanted = match directive.option("exit-code") {
        Some(text) => text
            .parse()
            .map_err(|_| format!("bad `exit-code={text}`"))?,
        None => default,
    };
    match output.exit {
        Exit::Code(code) if code == wanted => Ok(()),
        Exit::Code(code) => Err(format!("exit code {code}, expected {wanted}\n")),
        Exit::Signal(signal) => Err(format!("stopped by the signal {signal}\n")),
        Exit::Timeout => Err("did not end in time\n".into()),
    }
}

pub fn file_check(source: &str, prefix: &str, text: &str) -> Judgement {
    filecheck::check(source, prefix, text).map_err(|error| {
        let place = match error.rule_line {
            0 => String::new(),
            line => format!("rule on line {line}: {}\n", error.rule),
        };
        format!("{place}{}\n{}", error.message, error.context)
    })
}

/// Compares the whole text with a golden file.
pub fn golden(expected: &str, actual: &str) -> Judgement {
    let mut wanted = expected.trim_end().lines().map(str::trim_end);
    let mut found = actual.trim_end().lines().map(str::trim_end);
    for number in 1.. {
        match (wanted.next(), found.next()) {
            (None, None) => break,
            (left, right) if left == right => {}
            (left, right) => {
                let show = |line: Option<&str>| line.unwrap_or("the end of the text").to_string();
                let (left, right) = (show(left), show(right));
                return Err(format!(
                    "line {number}\n  expected: {left}\n  found:    {right}\n"
                ));
            }
        }
    }
    Ok(())
}

/// Leaves out what a text of the harness says about the standard error.
pub fn without_errors(text: &str) -> String {
    const START: &str = "standard error = {\n";
    const END: &str = "}\nstandard output = {\n";
    let start = text.find(START).map(|at| at + START.len());
    match (start, text.rfind(END)) {
        (Some(from), Some(to)) if from <= to => text[..from].to_string() + &text[to..],
        _ => text.to_string(),
    }
}

/// Judges a dump of compute results against a golden file, with a tolerance for floating point values.
///
/// More values than the golden file lists are fine, as they are for upstream.
pub fn typed_dump(expected: &str, actual: &str) -> Judgement {
    const TOLERANCE: f64 = 0.0001;
    let wanted: Vec<&str> = expected.trim_end().lines().collect();
    let found: Vec<&str> = actual.trim_end().lines().collect();
    let mut is_float = false;
    for (index, &line) in wanted.iter().enumerate() {
        let Some(&value) = found.get(index) else {
            return Err(format!(
                "the dump has {} lines, expected {}\n",
                found.len(),
                wanted.len()
            ));
        };
        let is_same = if let Some(name) = value.strip_prefix("type:") {
            is_float = matches!(name.trim(), "half" | "float" | "double");
            value.trim_end() == line.trim_end()
        } else if is_float {
            let number = |text: &str| text.trim().parse::<f64>().unwrap_or(0.0);
            let (left, right) = (number(line), number(value));
            left == right || (left.is_nan() && right.is_nan()) || (left - right).abs() <= TOLERANCE
        } else {
            value.trim() == line.trim()
        };
        if !is_same {
            let number = index + 1;
            return Err(format!(
                "line {number}\n  expected: {line}\n  found:    {value}\n"
            ));
        }
    }
    Ok(())
}

/// Compares the JSON inside two harness texts by structure, and the text around it exactly.
pub fn reflection(expected: &str, actual: &str) -> Judgement {
    /// Keys that `slangc` adds to what the reflection test of upstream prints.
    const EXTRA: [&str; 3] = ["version", "globalScope", "bindlessSpaceIndex"];
    const START: &str = "standard output = {\n";
    let split = |text: &str| {
        let (head, rest) = text
            .split_once(START)
            .ok_or("the text has no standard output")?;
        let body = rest
            .trim_end()
            .strip_suffix('}')
            .ok_or("the standard output has no end")?;
        Ok::<_, String>((head.trim_end().to_string(), Json::parse(body)))
    };
    let (wanted_head, wanted) = split(expected)?;
    let (head, found) = split(actual)?;
    let wanted = wanted.map_err(|error| format!("the golden file is not JSON: {error}\n"))?;
    golden(&wanted_head, &head)?;
    let found = found.map_err(|error| format!("the reflection is not JSON: {error}\n"))?;
    let differences = json::differences(&wanted, &found, &EXTRA);
    match differences.is_empty() {
        true => Ok(()),
        false => Err(differences.join("\n") + "\n"),
    }
}

/// Judges the diagnostics by the wording of the annotations, and returns what they ask for.
pub fn wording(
    source: &str,
    directive: &Directive,
    test: &str,
    output: &Output,
    text_of: impl Fn(&str) -> Option<String>,
) -> Result<Vec<Expectation>, String> {
    let prefix = directive.option("diag").unwrap_or_default();
    let annotations = diagnostics::parse_annotations(source, prefix);
    let rows = diagnostics::upstream_rows(&output.stderr_text());
    let exhaustive = directive.option("non-exhaustive").is_none();
    let consumed = diagnostics::check_wording(&annotations, &rows, exhaustive)?;
    exit_code(directive, output, 2)?;
    let translate = |&index: &usize| Expectation::new(&rows[index], test, &text_of);
    Ok(consumed.iter().map(translate).collect())
}

/// Judges the diagnostics by the translated expectations.
pub fn numbers(
    expected: &[Expectation],
    directive: &Directive,
    test: &str,
    output: &Output,
) -> Judgement {
    let rows = diagnostics::parse_rows(&output.stderr_text());
    let exhaustive = directive.option("non-exhaustive").is_none();
    diagnostics::check_numbers(expected, &rows, test, exhaustive)?;
    exit_code(directive, output, 2)
}

/// Prints the words of a buffer like upstream's `writeBinding`.
///
/// `scalar` is the name of the element type, or `None` for plain words.
pub fn dump_words(scalar: Option<&str>, words: &[u32]) -> String {
    let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    fn lines<const N: usize>(bytes: &[u8], print: impl Fn([u8; N]) -> String) -> String {
        let (chunks, _) = bytes.as_chunks::<N>();
        chunks.iter().map(|chunk| print(*chunk) + "\n").collect()
    }
    let float = |value: f64| match value {
        _ if value.is_nan() => "nan".to_string(),
        _ if value.is_infinite() => if value > 0.0 { "inf" } else { "-inf" }.to_string(),
        _ => format!("{value:.6}"),
    };
    let values = match scalar {
        Some("half") => lines(&bytes, |b| float(half_value(u16::from_le_bytes(b)) as f64)),
        Some("float") => lines(&bytes, |b| float(f32::from_le_bytes(b) as f64)),
        Some("double") => lines(&bytes, |b| float(f64::from_le_bytes(b))),
        Some("int8_t") => lines(&bytes, |b| i8::from_le_bytes(b).to_string()),
        Some("uint8_t") => lines(&bytes, |b| u8::from_le_bytes(b).to_string()),
        Some("int16_t") => lines(&bytes, |b| i16::from_le_bytes(b).to_string()),
        Some("uint16_t") => lines(&bytes, |b| u16::from_le_bytes(b).to_string()),
        Some("int32_t") => lines(&bytes, |b| i32::from_le_bytes(b).to_string()),
        Some("uint32_t") => lines(&bytes, |b| u32::from_le_bytes(b).to_string()),
        Some("int64_t" | "intptr_t") => lines(&bytes, |b| i64::from_le_bytes(b).to_string()),
        Some("uint64_t" | "uintptr_t") => lines(&bytes, |b| u64::from_le_bytes(b).to_string()),
        _ => words.iter().map(|word| format!("{word:X}\n")).collect(),
    };
    match scalar {
        Some(name) => format!("type: {name}\n{values}"),
        None => values,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output(code: i32, stdout: &str, stderr: &str) -> Output {
        Output {
            exit: Exit::Code(code),
            stdout: stdout.into(),
            stderr: stderr.into(),
        }
    }

    #[test]
    fn errors_can_be_left_out() {
        let text = harness_text(&output(2, "0 1\n", "a(1): error 2: }\n}\n"));
        let rest = "result code = 2\nstandard error = {\n}\nstandard output = {\n0 1\n}\n";
        assert_eq!(without_errors(&text), rest);
        assert_eq!(without_errors(rest), rest);
    }

    #[test]
    fn drops_only_the_embedded_source() {
        let text = "%1 = OpString \"a.slang\"\n%2 = OpString \"int x; \\\"\n// CHECK: y\nend\"\n%3 = OpExtInst %void %9 DebugSource %1 %2\n";
        let cleaned = drop_embedded_source(text);
        assert!(cleaned.contains("a.slang"));
        assert!(!cleaned.contains("CHECK: y"));
        assert!(cleaned.contains("%3 = OpExtInst"));
        assert_eq!(drop_embedded_source("a\nb"), "a\nb");
    }

    #[test]
    fn finds_missing_tools_and_crashes() {
        let text = "error[E00100]: failed to load downstream compiler 'dxc'\n";
        let tool = |command: &str, output: Output| missing_tool(command, &output);
        assert_eq!(tool("", output(1, "", text)).as_deref(), Some("dxc"));
        assert_eq!(
            tool("a -target dxil", output(2, "", "")).as_deref(),
            Some("dxc")
        );
        assert_eq!(tool("", output(0, "dxc", "")), None);
        let text = "error[E00100]: cannot check the code for wgsl, because there is no 'tint'; put it on the PATH\n";
        assert_eq!(missing_judge(&output(2, "", text)).as_deref(), Some("tint"));
        assert_eq!(missing_judge(&output(2, "", "error[E00100]: x")), None);
        assert!(is_internal_error(&output(
            1,
            "",
            "E99999\tinternal error\tx"
        )));
        assert!(!is_internal_error(&output(1, "", "error")));
    }

    #[test]
    fn prints_dumps_like_upstream() {
        assert_eq!(dump_words(None, &[10, 0xffff_ffff]), "A\nFFFFFFFF\n");
        assert_eq!(
            dump_words(Some("float"), &[1.5f32.to_bits()]),
            "type: float\n1.500000\n"
        );
        assert_eq!(
            dump_words(Some("half"), &[0x3c00_c000]),
            "type: half\n-2.000000\n1.000000\n"
        );
        assert_eq!(
            dump_words(Some("int64_t"), &[!0, !0]),
            "type: int64_t\n-1\n"
        );
    }

    #[test]
    fn compares_dumps_with_a_tolerance() {
        let expected = "type: float\n1.0\n2.0\n";
        assert_eq!(
            typed_dump(expected, "type: float\n1.00005\n2.0\n9.0\n"),
            Ok(())
        );
        assert!(typed_dump(expected, "type: float\n1.001\n2.0\n").is_err());
        assert!(typed_dump(expected, "type: float\n1.0\n").is_err());
        assert!(typed_dump("1\n", "2\n").is_err());
        assert!(typed_dump("1\n", "type: int32_t\n1\n").is_err());
    }

    #[test]
    fn compares_reflection_by_structure() {
        let text = |json: &str| harness_text(&output(0, json, ""));
        let expected = text("{\"a\": 1, \"b\": [2]}");
        assert_eq!(
            reflection(&expected, &text("{\"version\": 9, \"b\": [2], \"a\": 1}")),
            Ok(())
        );
        assert!(reflection(&expected, &text("{\"a\": 1, \"b\": [3]}")).is_err());
        assert!(
            reflection(&expected, &text(""))
                .unwrap_err()
                .contains("not JSON")
        );
        let warned = harness_text(&output(0, "{\"a\": 1, \"b\": [2]}", "warning\n"));
        assert!(reflection(&expected, &warned).is_err());
    }

    #[test]
    fn compares_golden_text() {
        assert_eq!(golden("a\nb \n\n", "a\nb"), Ok(()));
        assert!(golden("a\nb", "a").unwrap_err().contains("line 2"));
    }
}
