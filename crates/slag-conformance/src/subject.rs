//! The compilers under test, and the command lines that upstream's harness gives them.
//!
//! A subject is any program that takes the command line of `slangc`.
//! `slagc` also has to follow these rules, which upstream does not need:
//!
//! - `-enable-machine-readable-diagnostics` prints the same tab-separated rows as `slangc`.
//! - It exits with [`UNSUPPORTED_EXIT`] when it stops at something that it does not implement yet, after a diagnostic that says so.
//! - `slagc <file> <options> -run-main` takes the place of `slangi <file> <options>`. It runs `main`, or the function after `-entry`. The standard output holds only the text that the program prints. The exit code is 0 after a normal end, whatever `main` returns, and 1 if the program does not compile or stops with an error.
//! - `slagc <file> <options> -run <job>` runs a compute shader. The module `job` describes the job file and the output.
//! - `slagd` stands next to `slagc`, as `slangd` stands next to `slangc`, and speaks the language server protocol on its standard input and output.

use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::directive::unquote;
use crate::process::{self, Exit, Output};
use crate::work::{Cache, Test, digest};

/// The exit code for "not implemented yet", which no other result of a compiler uses.
pub const UNSUPPORTED_EXIT: i32 = 77;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The released `slangc` and `slangi`.
    Upstream,
    /// `slagc`.
    Slag,
}

impl Side {
    /// The name in the folders that belong to one side only.
    pub fn name(self) -> &'static str {
        match self {
            Side::Upstream => "upstream",
            Side::Slag => "slag",
        }
    }
}

pub struct Subject {
    pub side: Side,
    pub slangc: PathBuf,
    /// The unpacked sources that the commands run in.
    pub root: PathBuf,
    pub limit: Duration,
    /// Holds the answers of upstream, which never change for one version and one revision.
    pub cache: Option<Cache>,
    /// Tells the versions of the subject and of the sources apart in the cache.
    pub identity: String,
}

/// A finished command with the text to type it again.
#[derive(Clone, Debug)]
pub struct Run {
    pub command: String,
    pub output: Output,
}

impl Subject {
    pub fn slangc(&self, args: Vec<String>) -> Result<Run, String> {
        self.run(&self.slangc, args)
    }

    /// Runs `slangi`, or its counterpart in `slagc`.
    pub fn interpret(&self, args: Vec<String>) -> Result<Run, String> {
        match self.side {
            Side::Upstream => self.run(&self.slangc.with_file_name("slangi"), args),
            Side::Slag => {
                let mut args = args;
                args.push("-run-main".into());
                self.run(&self.slangc, args)
            }
        }
    }

    fn run(&self, program: &Path, args: Vec<String>) -> Result<Run, String> {
        let fail = |error: std::io::Error| format!("{}: {error}", program.display());
        let written = output_files(&args);
        let mut command = quote(&program.to_string_lossy());
        let mut key = format!("{}\n{}", self.identity, command);
        for arg in &args {
            let _ = write!(command, " {}", quote(arg));
            let _ = write!(key, "\n{arg}");
            let file = self.root.join(arg);
            if !written.contains(&arg.as_str())
                && let Ok(bytes) = fs::read(file)
            {
                let _ = write!(key, "\t{:x}", digest(&bytes));
            }
        }
        if let Some(cache) = &self.cache
            && let Some(output) = cache.load(&key)
        {
            // A stored answer is of no use when the files that the command wrote are gone.
            let is_complete = written.iter().all(|file| self.root.join(file).exists());
            if is_complete || output.exit != Exit::Code(0) {
                return Ok(Run { command, output });
            }
        }
        let output = process::run(program, &args, &self.root, self.limit).map_err(fail)?;
        if let Some(cache) = &self.cache {
            cache.store(&key, &output).map_err(fail)?;
        }
        Ok(Run { command, output })
    }
}

/// Lists the files that a command writes.
fn output_files(args: &[String]) -> Vec<&str> {
    let values = args.iter().zip(args.iter().skip(1));
    values
        .filter(|(option, file)| {
            matches!(
                option.as_str(),
                "-o" | "-separate-debug-info-output" | "-reflection-json"
            ) && *file != "-"
        })
        .map(|(_, file)| file.as_str())
        .collect()
}

/// Quotes an argument for a shell when it needs that.
fn quote(arg: &str) -> String {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || "-_./=,:+@%".contains(c);
    match !arg.is_empty() && arg.chars().all(is_plain) {
        true => arg.to_string(),
        false => format!("'{}'", arg.replace('\'', "'\\''")),
    }
}

/// Returns true for the options that choose an optimization level.
pub fn is_optimization(arg: &str) -> bool {
    let level = arg.strip_prefix("-O");
    level.is_some_and(|level| {
        matches!(
            level,
            "" | "0" | "1" | "2" | "3" | "none" | "default" | "high" | "maximal"
        )
    })
}

/// Expands `$dirname` and puts files that `-o` names without a folder next to the test, as upstream does.
fn expand(test: &Test) -> Vec<String> {
    let folder = test.path.rsplit_once('/').map_or(".", |(folder, _)| folder);
    let mut args: Vec<String> = test
        .directive
        .args
        .iter()
        .map(|arg| arg.replace("$dirname", folder))
        .collect();
    for index in 1..args.len() {
        let is_output = matches!(
            args[index - 1].as_str(),
            "-o" | "-separate-debug-info-output"
        );
        if is_output && args[index] != "-" && !args[index].contains('/') {
            args[index] = format!("{folder}/{}", args[index]);
        }
    }
    args
}

/// Builds the arguments of `slangc` for the commands that only compile.
pub fn compile_args(test: &Test) -> Vec<String> {
    let directive = &test.directive;
    let mut given = expand(test);
    // The harness reads this one itself.
    given.retain(|arg| arg != "-preserve-embedded-source");
    let mut args = Vec::new();
    if !given.iter().any(|arg| is_optimization(arg)) {
        args.push("-O0".to_string());
    }
    match directive.command.as_str() {
        "SIMPLE_EX" => {}
        "COMPILE" => given = given.iter().map(|arg| unquote(arg)).collect(),
        _ => args.push(test.path.clone()),
    }
    if directive.option("diag").is_some() {
        args.push("-enable-machine-readable-diagnostics".into());
    }
    if directive.option("no-downstream-validation").is_some()
        && directive
            .arg_values("-target")
            .iter()
            .any(|target| target.starts_with("spirv"))
    {
        args.push("-skip-spirv-validation".into());
    }
    args.extend(given);
    args
}

/// Asks for SPIR-V and DXIL as text, because the harness prints them that way and a program prints them as binary.
///
/// Some options work with the binary form only, so those lines keep it.
pub fn print_binary_as_text(args: &mut [String]) {
    let keeps_binary = |arg: &String| {
        arg == "-o"
            || arg == "-incomplete-library"
            || arg.starts_with("-source-embed")
            || arg.starts_with("-separate-debug-info")
    };
    if args.iter().any(keeps_binary) {
        return;
    }
    for index in 1..args.len() {
        if args[index - 1] == "-target" && matches!(args[index].as_str(), "spirv" | "dxil") {
            args[index].push_str("-asm");
        }
    }
}

/// Builds the arguments of `slangi`, which takes its own options before the file.
pub fn interpreter_args(test: &Test) -> Vec<String> {
    let mut args = Vec::new();
    let mut rest = Vec::new();
    let mut given = expand(test).into_iter();
    while let Some(arg) = given.next() {
        match arg.as_str() {
            "-disasm" => args.push(arg),
            "-entry" => {
                args.push(arg);
                args.extend(given.next());
            }
            _ => rest.push(arg),
        }
    }
    args.push(test.path.clone());
    args.extend(rest);
    args
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::directive;

    fn test(line: &str) -> Test {
        let directive = directive::parse("a/b.slang", line).unwrap().remove(0);
        Test {
            kind: directive.kind(false),
            path: "a/b.slang".into(),
            directive,
            hash: String::new(),
        }
    }

    #[test]
    fn builds_compiler_command_lines() {
        let args = |line: &str| compile_args(&test(line)).join(" ");
        assert_eq!(
            args("//TEST:SIMPLE(filecheck=C):-target spirv -o x.spv"),
            "-O0 a/b.slang -target spirv -o a/x.spv"
        );
        assert_eq!(
            args("//TEST:SIMPLE(diag=C):-O2 -o -"),
            "a/b.slang -enable-machine-readable-diagnostics -O2 -o -"
        );
        assert_eq!(
            args("//TEST:SIMPLE_EX:-v -preserve-embedded-source"),
            "-O0 -v"
        );
        assert_eq!(
            args("//TEST:COMPILE:$dirname/c.slang -D\"X\""),
            "-O0 a/c.slang -DX"
        );
        let mut binary = compile_args(&test("//TEST:SIMPLE:-target spirv"));
        print_binary_as_text(&mut binary);
        assert_eq!(binary.join(" "), "-O0 a/b.slang -target spirv-asm");
        let mut binary = compile_args(&test("//TEST:SIMPLE:-target dxil"));
        print_binary_as_text(&mut binary);
        assert_eq!(binary.join(" "), "-O0 a/b.slang -target dxil-asm");
    }

    #[test]
    fn puts_interpreter_options_before_the_file() {
        let line = "//TEST:INTERPRET(filecheck=C):-DX -entry f -disasm";
        assert_eq!(
            interpreter_args(&test(line)).join(" "),
            "-entry f -disasm a/b.slang -DX"
        );
    }

    #[test]
    fn quotes_arguments_for_a_shell() {
        assert_eq!(quote("-DX=1"), "-DX=1");
        assert_eq!(quote("a'b"), "'a'\\''b'");
        assert_eq!(
            output_files(&["-o", "-", "-o", "x"].map(String::from)),
            ["x"]
        );
    }
}
