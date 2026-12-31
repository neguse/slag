//! Runs test lines with a subject and collects the verdicts.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use crate::diagnostics::{self, Expectation};
use crate::directive::Kind;
use crate::gpu::Runner;
use crate::json::Json;
use crate::judge::{self, Judgement};
use crate::lang_server;
use crate::ledger::{Key, Ledger, State, Verdict};
use crate::process::{self, Exit, Output};
use crate::rewrite::Rewrites;
use crate::scope;
use crate::subject::{self, Run, Side, Subject, UNSUPPORTED_EXIT};
use crate::work::{Test, golden};

/// Everything that judging one line needs.
pub struct Lab {
    pub subject: Subject,
    /// Holds kernels, job files, and other files that no test names.
    pub scratch: PathBuf,
    pub expectations: BTreeMap<Key, Vec<Expectation>>,
    pub rewrites: Rewrites,
    pub ledger: Ledger,
    /// The programs that run shaders on a GPU, when the reader wants the compute tests to run there too.
    pub runners: Vec<Runner>,
    /// The tests that the GPU of a virtual Mac cannot judge.
    pub not_on_virtual: BTreeSet<String>,
    /// The program that follows SPIR-V with a debugger, when the reader wants the tests of debug information to be judged.
    pub spirv_debug: Option<PathBuf>,
    /// Keeps the full texts of lines that pass, which takes much memory for a full run.
    pub is_verbose: bool,
}

/// The result of one method for one line, with what a reader needs to understand it.
#[derive(Clone, Debug)]
pub struct Outcome {
    pub method: &'static str,
    pub verdict: Verdict,
    pub commands: Vec<String>,
    /// Why the line failed.
    pub detail: String,
    pub expected: String,
    pub actual: String,
    /// The translated annotations, when upstream passed by their wording.
    pub translation: Option<Vec<Expectation>>,
}

impl Outcome {
    pub fn new(method: &'static str, state: State, reason: Option<&str>) -> Self {
        Outcome {
            method,
            verdict: Verdict::Decided(state, reason.map(str::to_string)),
            commands: Vec::new(),
            detail: String::new(),
            expected: String::new(),
            actual: String::new(),
            translation: None,
        }
    }

    pub fn state(&self) -> Option<State> {
        match self.verdict {
            Verdict::Decided(state, _) => Some(state),
            Verdict::Skipped(_) => None,
        }
    }
}

impl Lab {
    fn judge_briefly(&self, test: &Test) -> Vec<Outcome> {
        let mut outcomes = self.judge(test);
        if !self.is_verbose {
            for outcome in &mut outcomes {
                outcome.actual = String::new();
                outcome.expected = String::new();
            }
        }
        outcomes
    }

    /// Judges one line with every method that the subject has for it.
    fn judge(&self, test: &Test) -> Vec<Outcome> {
        let path = self.subject.root.join(&test.path);
        let source = match fs::read(&path) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(_) if test.kind == Kind::Spec => String::new(),
            Err(error) => return vec![self.broken("text", format!("{}: {error}", test.path))],
        };
        if let Some((state, reason)) = scope::not_run(test) {
            return vec![Outcome::new(
                methods(test.kind, self.subject.side)[0],
                state,
                Some(reason),
            )];
        }
        if self.subject.side == Side::Slag
            && let Some(reason) = scope::out_of_slag(test, &source)
        {
            let methods = methods(test.kind, Side::Slag).iter();
            return methods
                .map(|name| Outcome::new(name, State::OutOfScope, Some(reason)))
                .collect();
        }
        let result = match test.kind {
            Kind::Text => self.text(test, &source).map(|outcome| vec![outcome]),
            Kind::Diag => self.diagnostics(test, &source),
            Kind::Console => self.console(test, &source).map(|outcome| vec![outcome]),
            Kind::Accept | Kind::Compile => self.accept(test).map(|outcome| vec![outcome]),
            Kind::Spec => self.example(test).map(|outcome| vec![outcome]),
            Kind::Other => match test.directive.command.as_str() {
                "SPVDB_DEBUGGER" => self.debug(test, &source),
                _ => self.other(test),
            }
            .map(|outcome| vec![outcome]),
            Kind::ComputeCpu | Kind::ComputeGpu => self.compute(test, &source),
            Kind::Reflection => self.reflection(test, &source).map(|outcome| vec![outcome]),
            Kind::LangServer => self.lang_server(test, &source).map(|outcome| vec![outcome]),
        };
        result.unwrap_or_else(|error| vec![self.broken("text", error)])
    }

    /// Reports a defect of the runner or of its surroundings.
    fn broken(&self, method: &'static str, error: String) -> Outcome {
        Outcome {
            verdict: Verdict::Skipped("runner-error".into()),
            detail: error,
            ..Outcome::new(method, State::Undecided, None)
        }
    }

    /// Turns a judgement into a state.
    pub fn decide(&self, method: &'static str, run: &Run, judgement: Judgement) -> Outcome {
        let output = &run.output;
        let missing = match self.subject.side {
            Side::Upstream => judge::missing_tool(&run.command, output),
            Side::Slag => judge::missing_judge(output),
        };
        let verdict = match (&judgement, missing) {
            (_, Some(tool)) => Verdict::Skipped(format!("tool-{tool}")),
            (Ok(()), None) => Verdict::Decided(State::Pass, None),
            (Err(_), None) => {
                let state = match self.subject.side {
                    Side::Upstream if judge::is_internal_error(output) => State::BrokenOracle,
                    Side::Slag if output.exit == Exit::Code(UNSUPPORTED_EXIT) => State::Unsupported,
                    _ => State::Fail,
                };
                Verdict::Decided(state, None)
            }
        };
        Outcome {
            verdict,
            commands: vec![run.command.clone()],
            detail: judgement.err().unwrap_or_default(),
            actual: judge::harness_text(output),
            ..Outcome::new(method, State::Pass, None)
        }
    }

    fn text(&self, test: &Test, source: &str) -> Result<Outcome, String> {
        let directive = &test.directive;
        let prefix = directive.option("filecheck").unwrap_or_default();
        let mut args = subject::compile_args(test);
        subject::print_binary_as_text(&mut args);
        let mut run = self.subject.slangc(args)?;
        if let Err(tool) = self.disassemble(&mut run.output)? {
            return Ok(Outcome {
                verdict: Verdict::Skipped(tool),
                commands: vec![run.command],
                ..Outcome::new("text", State::Undecided, None)
            });
        }
        let mut text = if directive.command == "SIMPLE_LINE" {
            first_line(&run.output)
        } else {
            judge::harness_text(&run.output)
        };
        let is_spirv = directive
            .arg_values("-target")
            .iter()
            .any(|name| name.starts_with("spirv"));
        if is_spirv && !directive.has_arg("-preserve-embedded-source") {
            text = judge::drop_embedded_source(&text);
        }
        let mut judgement = self.file_check(test, source, prefix, &text);
        if directive.command != "SIMPLE_LINE" {
            judgement = judgement.and(judge::exit_code(directive, &run.output, 0));
        }
        Ok(Outcome {
            expected: rules(source, prefix),
            actual: text,
            ..self.decide("text", &run, judgement)
        })
    }

    /// Compares an output with the rules of a test and with the ones that replace them.
    pub fn file_check(
        &self,
        test: &Test,
        source: &str,
        prefix: &str,
        text: &str,
    ) -> Result<(), String> {
        let judgement = judge::file_check(source, prefix, text);
        let new = self.rewrites.source(&test.path, &test.hash, source, prefix);
        let Some(new) = new else {
            return judgement;
        };
        let other = new.and_then(|new| judge::file_check(&new, prefix, text));
        match self.subject.side {
            // A rule that upstream does not fulfil says something else than its test.
            Side::Upstream => judgement.and(other),
            Side::Slag => judgement.or(other),
        }
    }

    /// Turns binary SPIR-V on the standard output into text, or returns the tool that is missing.
    fn disassemble(&self, output: &mut Output) -> Result<Result<(), String>, String> {
        const MAGIC: [u8; 4] = 0x0723_0203u32.to_le_bytes();
        if !output.stdout.starts_with(&MAGIC) {
            return Ok(Ok(()));
        }
        if !process::has_tool("spirv-dis") {
            return Ok(Err("tool-spirv-dis".into()));
        }
        let name = format!("{:?}.spv", thread::current().id());
        let file = self.scratch.join(name);
        fs::write(&file, &output.stdout).map_err(|error| error.to_string())?;
        let args = ["--no-color", "--comment", &file.to_string_lossy()].map(str::to_string);
        let text = process::run(
            Path::new("spirv-dis"),
            &args,
            &self.scratch,
            self.subject.limit,
        );
        output.stdout = text.map_err(|error| error.to_string())?.stdout;
        Ok(Ok(()))
    }

    fn diagnostics(&self, test: &Test, source: &str) -> Result<Vec<Outcome>, String> {
        let directive = &test.directive;
        let args = subject::compile_args(test);
        let run = self.subject.slangc(args)?;
        let mut outcomes = Vec::new();
        let mut translation = None;
        if self.subject.side == Side::Upstream {
            let text_of = |file: &str| self.text_of(file);
            let judgement = judge::wording(source, directive, &test.path, &run.output, text_of);
            translation = judgement.as_ref().ok().cloned();
            outcomes.push(Outcome {
                expected: annotations(source, directive.option("diag").unwrap_or_default()),
                translation: translation.clone(),
                ..self.decide("wording", &run, judgement.map(drop))
            });
        }
        let stored = self.expectations.get(&(test.path.clone(), directive.index));
        let number = match stored.or(translation.as_ref()) {
            Some(expected) => {
                let judgement = judge::numbers(expected, directive, &test.path, &run.output);
                let lines: Vec<String> = expected.iter().map(Expectation::describe).collect();
                Outcome {
                    expected: lines.join("\n") + "\n",
                    ..self.decide("number", &run, judgement)
                }
            }
            None => {
                let first = outcomes.first();
                let verdict = first.map(|outcome| outcome.verdict.clone());
                let undecided = Outcome::new("number", State::Undecided, Some("no-expectation"));
                match verdict {
                    Some(verdict @ Verdict::Skipped(_)) => Outcome {
                        verdict,
                        ..undecided
                    },
                    _ => undecided,
                }
            }
        };
        outcomes.push(number);
        Ok(outcomes)
    }

    fn console(&self, test: &Test, source: &str) -> Result<Outcome, String> {
        let directive = &test.directive;
        let args = subject::interpreter_args(test);
        let mut run = self.subject.interpret(args)?;
        // `slangi` returns the result of `main`, and the harness takes every result that is not negative for a success.
        // Its own failure is the negative number `SLANG_FAIL`, whose lowest byte is 5.
        if self.subject.side == Side::Upstream
            && let Exit::Code(code) = run.output.exit
        {
            run.output.exit = Exit::Code((code == 5 || code > 127) as i32);
        }
        let prefix = directive.option("filecheck").unwrap_or_default();
        let text = judge::harness_text(&run.output);
        let judgement = self
            .file_check(test, source, prefix, &text)
            .and(judge::exit_code(directive, &run.output, 0));
        let method = methods(Kind::Console, self.subject.side)[0];
        Ok(Outcome {
            expected: rules(source, prefix),
            ..self.decide(method, &run, judgement)
        })
    }

    fn accept(&self, test: &Test) -> Result<Outcome, String> {
        let run = self.subject.slangc(subject::compile_args(test))?;
        let judgement = judge::exit_code(&test.directive, &run.output, 0)
            .map_err(|error| error + &judge::harness_text(&run.output));
        Ok(self.decide("exit", &run, judgement))
    }

    /// Compiles an example of the specification.
    ///
    /// The examples do not say whether they are valid, so the answer of upstream is the expectation for slag.
    fn example(&self, test: &Test) -> Result<Outcome, String> {
        let args = ["-no-codegen", "-enable-machine-readable-diagnostics"].map(str::to_string);
        let args = [vec![example_file(test)], args.to_vec()].concat();
        let run = self.subject.slangc(args)?;
        let is_accepted = run.output.exit == Exit::Code(0);
        if self.subject.side == Side::Upstream {
            let is_broken = judge::is_internal_error(&run.output);
            let judgement = if is_broken {
                Err("no answer\n".into())
            } else {
                Ok(())
            };
            let method = if is_accepted || is_broken {
                "accept"
            } else {
                "reject"
            };
            return Ok(self.decide(method, &run, judgement));
        }
        let answer = self
            .ledger
            .rows
            .get(&(test.path.clone(), test.directive.index));
        let Some(method) = answer
            .and_then(|row| row.upstream.first())
            .map(|cell| &cell.method)
        else {
            return Ok(Outcome::new(
                "accept",
                State::Undecided,
                Some("no-expectation"),
            ));
        };
        let (method, wanted) = if method == "accept" {
            ("accept", true)
        } else {
            ("reject", false)
        };
        let judgement = match is_accepted == wanted {
            true => Ok(()),
            false => Err(format!("upstream answers `{method}`\n")),
        };
        Ok(self.decide(method, &run, judgement))
    }

    /// Judges the reflection JSON by structure, or by rules when the test has them.
    fn reflection(&self, test: &Test, source: &str) -> Result<Outcome, String> {
        let directive = &test.directive;
        let name = format!(
            "{}-{}.reflection",
            test.path.replace('/', "-"),
            directive.index
        );
        let file = self.scratch.join(name).to_string_lossy().into_owned();
        let mut args = subject::compile_args(test);
        args.extend(["-reflection-json".to_string(), file.clone()]);
        let run = self.subject.slangc(args)?;
        let mut shown = run.output.clone();
        let written = if shown.exit == Exit::Code(0) {
            fs::read(&file).ok()
        } else {
            None
        };
        shown.stdout = written.unwrap_or_default();
        // The reflection tool of upstream prints diagnostics only when the compilation fails.
        if shown.exit == Exit::Code(0) {
            shown.stderr.clear();
        }
        let actual = judge::harness_text(&shown);
        let (expected, judgement) = if directive.option("diag").is_some() {
            // That tool prints no rows for the annotations to match, so only the failure counts.
            (String::new(), judge::exit_code(directive, &run.output, 2))
        } else if let Some(prefix) = directive.option("filecheck") {
            (
                rules(source, prefix),
                judge::file_check(source, prefix, &actual),
            )
        } else {
            let is_cpu = directive.command == "CPU_REFLECTION";
            let read = |ending| golden(&self.subject.root, &test.path, directive.index, ending);
            let expected = read(".64.expected")
                .filter(|_| is_cpu)
                .or_else(|| read(".expected"));
            let expected = expected.ok_or("the golden file is missing")?;
            let judgement = judge::reflection(&expected, &actual);
            (expected, judgement)
        };
        Ok(Outcome {
            expected,
            actual,
            ..self.decide("json", &run, judgement)
        })
    }

    /// Plays the session of an editor that the comments of the test describe.
    fn lang_server(&self, test: &Test, source: &str) -> Result<Outcome, String> {
        let server = self.subject.slangc.with_file_name(match self.subject.side {
            Side::Upstream => "slangd",
            Side::Slag => "slagd",
        });
        let file = self.subject.root.join(&test.path);
        let answer = lang_server::play(&server, &file, source, test, self.subject.limit);
        let (expected, judgement) = match (test.directive.option("filecheck"), &answer) {
            (_, Err(error)) => (String::new(), Err(format!("{error}\n"))),
            (Some(prefix), Ok(text)) => {
                let (source, text) = (
                    lang_server::one_spelling(source),
                    lang_server::one_spelling(text),
                );
                (
                    rules(&source, prefix),
                    judge::file_check(&source, prefix, &text),
                )
            }
            (None, Ok(text)) => {
                let expected = lang_server::expected_text(&self.subject.root, &test.path);
                let expected = expected.ok_or("the golden file is missing")?;
                let judgement = lang_server::golden(
                    &lang_server::one_spelling(&expected),
                    &lang_server::one_spelling(text),
                );
                (expected, judgement)
            }
        };
        let state = if judgement.is_ok() {
            State::Pass
        } else {
            State::Fail
        };
        Ok(Outcome {
            commands: vec![server.to_string_lossy().into_owned()],
            detail: judgement.err().unwrap_or_default(),
            expected,
            actual: answer.unwrap_or_default(),
            ..Outcome::new("protocol", state, None)
        })
    }

    /// Judges the lines whose golden file holds what upstream prints.
    ///
    /// Slag words its diagnostics in its own way, so of them only the numbers and places count.
    fn other(&self, test: &Test) -> Result<Outcome, String> {
        let args = subject::compile_args(test);
        let expected = golden(
            &self.subject.root,
            &test.path,
            test.directive.index,
            ".expected",
        );
        let expected = expected.ok_or("the golden file is missing")?;
        let asks_for_line = test.directive.command == "SIMPLE_LINE";
        let mut in_rows = args.clone();
        in_rows.push("-enable-machine-readable-diagnostics".into());
        if asks_for_line || self.subject.side == Side::Upstream {
            let run = self.subject.slangc(args)?;
            let actual = match asks_for_line {
                true => first_line(&run.output),
                false => judge::harness_text(&run.output),
            };
            let judgement = judge::golden(&expected, &actual);
            let translation = match asks_for_line {
                true => None,
                false => Some(self.all_diagnostics(test, in_rows)?),
            };
            return Ok(Outcome {
                expected,
                actual,
                translation,
                ..self.decide("text", &run, judgement)
            });
        }
        let stored = self
            .expectations
            .get(&(test.path.clone(), test.directive.index));
        let Some(stored) = stored else {
            return Ok(Outcome::new(
                "text",
                State::Undecided,
                Some("no-expectation"),
            ));
        };
        let run = self.subject.slangc(in_rows)?;
        let actual = judge::harness_text(&run.output);
        let rows = diagnostics::parse_rows(&run.output.stderr_text());
        let judgement = judge::golden(
            &judge::without_errors(&expected),
            &judge::without_errors(&actual),
        );
        let judgement =
            judgement.and_then(|()| diagnostics::check_numbers(stored, &rows, &test.path, true));
        Ok(Outcome {
            expected,
            actual,
            ..self.decide("text", &run, judgement)
        })
    }

    /// Translates everything that upstream reports for a test.
    fn all_diagnostics(&self, test: &Test, args: Vec<String>) -> Result<Vec<Expectation>, String> {
        let run = self.subject.slangc(args)?;
        let rows = diagnostics::upstream_rows(&run.output.stderr_text());
        let translate = |row| Expectation::new(row, &test.path, |file| self.text_of(file));
        Ok(rows.iter().map(translate).collect())
    }

    /// The text of a file of the tests.
    fn text_of(&self, file: &str) -> Option<String> {
        let bytes = fs::read(self.subject.root.join(file)).ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }
}

pub fn read_json(file: &str) -> Result<Json, String> {
    let bytes = fs::read(file).map_err(|error| format!("{file}: {error}"))?;
    Json::parse(&String::from_utf8_lossy(&bytes)).map_err(|error| format!("{file}: {error}"))
}

/// Names the ways to judge a kind, which are the methods of its ledger cells.
pub fn methods(kind: Kind, side: Side) -> &'static [&'static str] {
    match (kind, side) {
        (Kind::Text | Kind::Other, _) => &["text"],
        (Kind::Diag, Side::Upstream) => &["wording", "number"],
        (Kind::Diag, Side::Slag) => &["number"],
        (Kind::ComputeCpu, Side::Upstream) => &["cpu"],
        // Upstream makes DXIL only with a compiler that its release does not have everywhere.
        (Kind::ComputeGpu, Side::Upstream) => &["gpu", "vulkan", "lavapipe", "moltenvk"],
        (Kind::ComputeCpu | Kind::Console, Side::Slag) => &["interp"],
        (Kind::ComputeGpu, Side::Slag) => &[
            "interp", "gpu", "vulkan", "lavapipe", "moltenvk", "vkd3d", "direct3d",
        ],
        (Kind::Console, Side::Upstream) => &["run"],
        (Kind::Accept | Kind::Compile, _) => &["exit"],
        (Kind::Reflection, _) => &["json"],
        (Kind::LangServer, _) => &["protocol"],
        (Kind::Spec, _) => &["accept"],
    }
}

/// Returns the place of an example inside the unpacked sources.
pub fn example_file(test: &Test) -> String {
    let stem = test
        .path
        .rsplit('/')
        .next()
        .unwrap_or(&test.path)
        .trim_end_matches(".md");
    format!("spec-examples/{stem}-{:02}.slang", test.directive.index)
}

/// Prints the line of the first diagnostic, which is all that `SIMPLE_LINE` looks at.
fn first_line(output: &Output) -> String {
    match diagnostics::first_line(&output.stderr_text()) {
        Some(line) => format!("{line}\n"),
        None => "No output diagnostics\n".into(),
    }
}

/// Lists the lines of a test file that hold the rules with `prefix`.
pub fn rules(source: &str, prefix: &str) -> String {
    let lines = (1..).zip(source.lines()).filter(|(_, line)| {
        line.split(prefix)
            .skip(1)
            .any(|rest| rest.starts_with([':', '-', '{']))
    });
    lines
        .map(|(number, line)| format!("{number:5} {}\n", line.trim()))
        .collect()
}

fn annotations(source: &str, prefix: &str) -> String {
    let found = diagnostics::parse_annotations(source, prefix);
    let show = |annotation: &diagnostics::Annotation| {
        let place = annotation
            .carets
            .map_or("anywhere".into(), |(line, start, end)| {
                format!("{line}:{start}-{line}:{end}")
            });
        format!("{place}\t{}\n", annotation.text)
    };
    found.iter().map(show).collect()
}

/// Does something with every item in several threads, and gives the results in the order of the items.
pub fn in_parallel<T: Sync, R: Send>(
    jobs: usize,
    items: &[T],
    work: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let finished = Mutex::new(BTreeMap::new());
    thread::scope(|scope| {
        for _ in 0..jobs.max(1) {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = items.get(index) else {
                        break;
                    };
                    let result = work(item);
                    finished
                        .lock()
                        .unwrap_or_else(|error| error.into_inner())
                        .insert(index, result);
                }
            });
        }
    });
    let finished = finished
        .into_inner()
        .unwrap_or_else(|error| error.into_inner());
    finished.into_values().collect()
}

/// Judges `tests` with several threads and calls `report` in the order of `tests`.
///
/// Lines of one file run one after another, because they may write the same files.
pub fn run_all(
    lab: &Lab,
    tests: &[&Test],
    jobs: usize,
    mut report: impl FnMut(&Test, Vec<Outcome>),
) {
    let groups: Vec<&[&Test]> = tests.chunk_by(|a, b| a.path == b.path).collect();
    let all = in_parallel(jobs, &groups, |group| judge_group(lab, group));
    for (test, outcomes) in tests.iter().zip(all.into_iter().flatten()) {
        report(test, outcomes);
    }
}

/// Judges the lines of one file in order.
fn judge_group(lab: &Lab, group: &[&Test]) -> Vec<Vec<Outcome>> {
    // A line that waits for a skipped line lacks its input, so it says nothing about the subject.
    let mut lost: Vec<(&str, Verdict)> = Vec::new();
    let mut results = Vec::new();
    for test in group {
        let directive = &test.directive;
        let mut outcomes = lab.judge_briefly(test);
        if let Some(wait) = directive.option("wait")
            && let Some((_, reason)) = lost.iter().find(|(id, _)| *id == wait)
        {
            for outcome in &mut outcomes {
                outcome.verdict = reason.clone();
            }
        }
        let skipped = outcomes
            .iter()
            .find(|one| matches!(one.verdict, Verdict::Skipped(_)));
        if let (Some(id), Some(outcome)) = (directive.option("id"), skipped) {
            lost.push((id, outcome.verdict.clone()));
        }
        results.push(outcomes);
    }
    results
}

/// Runs the lines that write modules, so that other lines find them.
///
/// The files run at the same time, but the lines of one file keep their order.
pub fn prepare(lab: &Lab, tests: &[Test], jobs: usize, is_wanted: impl Fn(&Test) -> bool) {
    let writes = |test: &&Test| {
        let directive = &test.directive;
        test.kind == Kind::Compile || directive.option("id").is_some()
    };
    let first: Vec<&Test> = tests
        .iter()
        .filter(writes)
        .filter(|test| is_wanted(test))
        .collect();
    run_all(lab, &first, jobs, |_, _| {});
}
