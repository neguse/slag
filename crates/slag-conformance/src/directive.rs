//! Reads the `//TEST:...` lines of upstream test files.

use std::collections::BTreeSet;

/// The file name endings that upstream's harness looks at.
const EXTENSIONS: [&str; 19] = [
    ".slang.md",
    ".slang",
    ".hlsl",
    ".fx",
    ".glsl",
    ".vert",
    ".frag",
    ".geom",
    ".tesc",
    ".tese",
    ".comp",
    ".internal",
    ".ahit",
    ".chit",
    ".miss",
    ".rgen",
    ".c",
    ".cpp",
    ".cu",
];

/// Returns true for the files that hold test lines.
///
/// Upstream turns a file off by adding `.disabled` to its name. Its lines still count, so that the ledger can say why they do not run.
pub fn is_test_file(name: &str) -> bool {
    name.ends_with(DISABLED) || EXTENSIONS.iter().any(|extension| name.ends_with(extension))
}

const DISABLED: &str = ".disabled";

/// What a test line looks at, which decides how it is judged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// FileCheck over the compiler's output.
    Text,
    Diag,
    /// A compute test that upstream also runs on the CPU.
    ComputeCpu,
    /// A compute test that upstream runs only on a GPU.
    ComputeGpu,
    /// `printf` output of upstream's interpreter.
    Console,
    /// Only the exit code counts.
    Accept,
    /// Writes a module that other lines read.
    Compile,
    Reflection,
    LangServer,
    Other,
    /// A code example of the specification.
    Spec,
}

impl Kind {
    /// In the order of the table in `docs/conformance.md`.
    pub const ALL: [Kind; 11] = [
        Kind::Text,
        Kind::Diag,
        Kind::ComputeCpu,
        Kind::ComputeGpu,
        Kind::Console,
        Kind::Accept,
        Kind::Compile,
        Kind::Reflection,
        Kind::LangServer,
        Kind::Other,
        Kind::Spec,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Kind::Text => "text",
            Kind::Diag => "diag",
            Kind::ComputeCpu => "compute-cpu",
            Kind::ComputeGpu => "compute-gpu",
            Kind::Console => "console",
            Kind::Accept => "accept",
            Kind::Compile => "compile",
            Kind::Reflection => "reflection",
            Kind::LangServer => "lang-server",
            Kind::Other => "other",
            Kind::Spec => "spec",
        }
    }

    pub fn parse(id: &str) -> Option<Self> {
        Kind::ALL.into_iter().find(|kind| kind.id() == id)
    }
}

/// One enabled `//TEST:` line.
#[derive(Clone, Debug, PartialEq)]
pub struct Directive {
    /// Counts the disabled lines too, because upstream names golden files after it.
    pub index: usize,
    /// The 1-based line in the file.
    pub line: usize,
    pub command: String,
    pub options: Vec<(String, String)>,
    /// Split at white space, with quotes kept as upstream keeps them.
    pub args: Vec<String>,
    /// The whole file is turned off, so upstream never runs the line.
    pub is_ignored: bool,
}

impl Directive {
    pub fn option(&self, name: &str) -> Option<&str> {
        let found = self.options.iter().find(|(key, _)| key == name);
        found.map(|(_, value)| value.as_str())
    }

    /// Returns true if `name` is among the arguments.
    pub fn has_arg(&self, name: &str) -> bool {
        self.args.iter().any(|arg| arg == name)
    }

    /// Returns the values that follow each occurrence of `name`.
    pub fn arg_values(&self, name: &str) -> Vec<&str> {
        let values = self.args.iter().skip(1).zip(&self.args);
        values
            .filter(|(_, key)| *key == name)
            .map(|(value, _)| value.as_str())
            .collect()
    }

    pub fn is_compute(&self) -> bool {
        matches!(
            self.command.as_str(),
            "COMPARE_COMPUTE" | "COMPARE_COMPUTE_EX" | "COMPARE_RENDER_COMPUTE"
        )
    }

    /// Returns the APIs that a compute test names, or that its other options imply.
    pub fn compute_targets(&self) -> BTreeSet<&'static str> {
        const ALL: [&str; 9] = [
            "cpu", "cuda", "dx11", "dx12", "glsl", "llvm", "metal", "vk", "wgpu",
        ];
        let known = |name: &str| ALL.into_iter().find(|target| *target == name);
        if let Some(list) = self.option("targets") {
            let mut targets = BTreeSet::new();
            for item in list.split('+') {
                let mut names = item.trim().split('-');
                match names.next() {
                    Some("all") => {
                        targets.extend(ALL);
                        for name in names.filter_map(known) {
                            targets.remove(name);
                        }
                    }
                    Some(name) => targets.extend(known(name)),
                    None => {}
                }
            }
            return targets;
        }
        // Older lines name the API with an argument.
        let named = self
            .args
            .iter()
            .filter_map(|arg| match arg.strip_prefix('-')? {
                "vulkan" => Some("vk"),
                "d3d11" => Some("dx11"),
                "d3d12" => Some("dx12"),
                name => known(name),
            });
        let named: BTreeSet<_> = named.collect();
        if named.is_empty() { ALL.into() } else { named }
    }

    /// `has_golden` tells whether a file with the expected output lies next to the test.
    pub fn kind(&self, has_golden: bool) -> Kind {
        match self.command.as_str() {
            "SIMPLE" | "SIMPLE_EX" | "COMMAND_LINE_SIMPLE" | "SIMPLE_LINE" => {
                if self.option("diag").is_some() {
                    Kind::Diag
                } else if self.option("filecheck").is_some() {
                    Kind::Text
                } else if has_golden || self.command == "SIMPLE_LINE" {
                    Kind::Other
                } else {
                    Kind::Accept
                }
            }
            "INTERPRET" => Kind::Console,
            "COMPILE" => Kind::Compile,
            "REFLECTION" | "CPU_REFLECTION" => Kind::Reflection,
            "LANG_SERVER" => Kind::LangServer,
            _ if self.is_compute() && self.compute_targets().contains("cpu") => Kind::ComputeCpu,
            _ if self.is_compute() => Kind::ComputeGpu,
            _ => Kind::Other,
        }
    }
}

/// Reads the enabled test lines of a file.
pub fn parse(name: &str, text: &str) -> Result<Vec<Directive>, String> {
    let mut found = Vec::new();
    let mut is_ignored = name.ends_with(DISABLED);
    let mut index = 0;
    for (number, line) in (1..).zip(text.split('\n')) {
        let Some((keyword, rest)) = split_keyword(line.trim_end_matches('\r')) else {
            continue;
        };
        if keyword == "TEST_IGNORE_FILE" {
            is_ignored = true;
            continue;
        }
        let enabled = keyword.strip_prefix("DISABLE_");
        let name = enabled.unwrap_or(keyword);
        match name {
            "TEST_INPUT" => continue,
            "TEST" | "DIAGNOSTIC_TEST" => {}
            _ if name.ends_with("_TEST") || name.starts_with("TEST_") => {
                return Err(format!("line {number}: unknown keyword `{keyword}`"));
            }
            _ => continue,
        }
        let mut directive = parse_directive(rest)
            .ok_or_else(|| format!("line {number}: cannot read the test line"))?;
        directive.index = index;
        directive.line = number;
        index += 1;
        if enabled.is_none() {
            found.push(directive);
        }
    }
    for directive in &mut found {
        directive.is_ignored = is_ignored;
    }
    Ok(found)
}

/// Splits `//TEST:rest` into the keyword and `:rest`.
fn split_keyword(line: &str) -> Option<(&str, &str)> {
    let comment = line.trim_start_matches([' ', '\t']).strip_prefix("//")?;
    let body = comment
        .trim_start_matches('/')
        .trim_start_matches([' ', '\t']);
    let is_name = |c: char| c.is_ascii_alphabetic() || c == '_';
    let (keyword, rest) = body.split_at(body.find(|c| !is_name(c)).unwrap_or(body.len()));
    let ends = rest.is_empty() || rest.starts_with([':', '(']);
    (ends && !keyword.is_empty()).then_some((keyword, rest))
}

/// Reads `:COMMAND(option, option=value):arguments`.
fn parse_directive(text: &str) -> Option<Directive> {
    let text = text.strip_prefix(':')?;
    let (command, mut rest) = text.split_at(text.find(['(', ':'])?);
    let mut options = Vec::new();
    if let Some(tail) = rest.strip_prefix('(') {
        let (list, tail) = tail.split_once(')')?;
        for item in list.split(',').filter(|item| !item.trim().is_empty()) {
            let (key, value) = item.split_once('=').unwrap_or((item, ""));
            options.push((key.trim().to_string(), value.trim().to_string()));
        }
        rest = tail;
    }
    Some(Directive {
        index: 0,
        line: 0,
        command: command.trim().to_string(),
        options,
        args: split_args(rest.strip_prefix(':')?),
        is_ignored: false,
    })
}

/// Splits at white space outside quotes and keeps the quotes.
fn split_args(text: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c.is_whitespace() && !quoted {
            if !current.is_empty() {
                args.push(std::mem::take(&mut current));
            }
            continue;
        }
        current.push(c);
        match c {
            '"' => quoted = !quoted,
            '\\' if quoted => current.extend(chars.next()),
            _ => {}
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}

/// Removes the quotes of an argument, for the commands where upstream does so.
pub fn unquote(arg: &str) -> String {
    let mut plain = String::new();
    let mut chars = arg.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {}
            '\\' => plain.push(match chars.next() {
                Some('n') => '\n',
                Some('t') => '\t',
                Some(other) => other,
                None => '\\',
            }),
            _ => plain.push(c),
        }
    }
    plain
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_commands_options_and_arguments() {
        let text = "//TEST:SIMPLE(filecheck=CHECK, exit-code=2):-D\"A B\" -target  spirv\r\n  ///  TEST:INTERPRET(diag=X):";
        let found = parse("a.slang", text).unwrap();
        assert_eq!(found[0].option("filecheck"), Some("CHECK"));
        assert_eq!(found[0].option("exit-code"), Some("2"));
        assert_eq!(found[0].args, ["-D\"A B\"", "-target", "spirv"]);
        assert_eq!(found[0].arg_values("-target"), ["spirv"]);
        assert_eq!((found[1].index, found[1].line), (1, 2));
        assert_eq!(unquote(&found[0].args[0]), "-DA B");
    }

    #[test]
    fn skips_disabled_lines_but_counts_them() {
        let text = "//DISABLE_TEST:SIMPLE:\n//TEST:SIMPLE:\n//TEST_INPUT: x\n// TEST: not one";
        assert!(
            parse("a.slang", text).is_err(),
            "a prose comment that starts with `TEST:` is malformed"
        );
        let found = parse("a.slang", text.rsplit_once('\n').unwrap().0).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].index, 1);
        assert!(!found[0].is_ignored);
        let ignored = parse("a.slang", "//TEST:SIMPLE:\n//TEST_IGNORE_FILE:").unwrap();
        assert!(ignored[0].is_ignored);
        assert!(parse("a.slang.disabled", "//TEST:SIMPLE:").unwrap()[0].is_ignored);
        assert!(parse("a.slang", "//MY_TEST:SIMPLE:").is_err());
    }

    #[test]
    fn classifies_lines() {
        let kind = |text: &str| parse("a.slang", text).unwrap()[0].kind(false);
        assert_eq!(kind("//TEST:SIMPLE(diag=A,filecheck=B):"), Kind::Diag);
        assert_eq!(kind("//TEST:SIMPLE_EX:-v"), Kind::Accept);
        assert_eq!(
            kind("//TEST:COMPARE_COMPUTE:-shaderobj").id(),
            "compute-cpu"
        );
    }

    #[test]
    fn expands_target_lists() {
        let targets = |text: &str| parse("a.slang", text).unwrap()[0].compute_targets();
        let of = |text: &str| targets(text).into_iter().collect::<Vec<_>>().join(" ");
        assert_eq!(of("//TEST:COMPARE_COMPUTE(targets=vk+metal):"), "metal vk");
        assert_eq!(
            of("//TEST:COMPARE_COMPUTE(targets=all-cpu-cuda):"),
            "dx11 dx12 glsl llvm metal vk wgpu"
        );
        assert_eq!(of("//TEST:COMPARE_COMPUTE:-vk -shaderobj"), "vk");
    }
}
