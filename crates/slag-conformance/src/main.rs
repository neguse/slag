//! Judges a Slang compiler by upstream's tests and keeps the results in a ledger.
//!
//! `docs/conformance.md` says what counts as compatible, and the usage text below lists the commands.

mod bind;
mod compare;
mod compute;
mod debug;
mod diagnostics;
mod directive;
mod filecheck;
mod gpu;
mod host;
mod job;
mod json;
mod judge;
mod lang_server;
mod ledger;
mod loose;
mod passes;
mod phi;
mod process;
mod regex;
mod report;
mod rewrite;
mod runner;
mod scope;
mod subject;
mod test_input;
mod texture;
mod work;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use bind::Machine;
use diagnostics::Expectation;
use directive::{Directive, Kind};
use gpu::Runner;
use job::Pipeline;
use ledger::{Key, Ledger, Row, State, Verdict};
use rewrite::Rewrites;
use runner::{Lab, Outcome};
use subject::{Side, Subject};
use work::{Cache, Test};

const USAGE: &str = "\
usage: slag-conformance <command> [options] [path text]

commands
  run       judge the selected lines and explain the failures; the ledger stays as it is
  update    judge the selected lines and write the results to the ledger
  compare   show the text lines that slag fails next to what upstream prints for them
  rules     fail if a rule in `rules.txt` checks nothing, or does not hold for upstream and slag
  check     fail if the ledger does not match the pinned revision, a line stopped passing,
            a line fails that the ledger calls undecided, or a known difference is gone
  passes    run what the passes leave for each target, without a GPU, and fail if the values are not
            the expected ones and `passes.tsv` does not say why
  summary   count the states of the ledger by kind
  expect    translate the wording of the diagnostic tests into numbers and positions
  jobs      print the path and the job file of each compute test
  list      print the selected lines

selection
  <path text>       only paths that contain the text
  --kind KIND       text, diag, compute-cpu, compute-gpu, console, accept, compile, reflection,
                    lang-server, other, or spec
  --index N         only the lines with this index in their file
  --state STATE     only lines that have this state in the ledger, such as 不合格
  --sample N        about N lines, always the same ones

options
  --verbose         print the command, the expected text, and the actual text of every line
  --jobs N          number of commands at the same time (4)
  --timeout SECONDS limit for one command (300)
  --ledger-only     let `check` skip the run
  --texts DIR       let `compare` also store both outputs of every line there
  --target-run FILE the program that `passes` needs, `target-run` of slag-passes (TARGET_RUN)
  --stand-in        let `passes` also compare with the run of `slagc` in place of each target
  --metal-run FILE  also run the compute tests on the GPU, with the program of tools/metal-run.m (METAL_RUN)
  --vulkan-run FILE also run them with Vulkan, with the program of tools/vulkan-run.c (VULKAN_RUN)
  --vulkan-driver FILE
                    the library of a driver for it, instead of the one that the system chooses (VULKAN_DRIVER);
                    given twice, both run, when one of them is MoltenVK
  --direct3d-run FILE
                    also run them with Direct3D 12, with the program of tools/d3d12-run.c (DIRECT3D_RUN)
  --direct3d-adapter NAME
                    what that program calls the adapter, instead of the first one (DIRECT3D_ADAPTER)
  --spirv-debug FILE
                    also judge the tests with a debugger, with the program of tools/upstream/debugger.py (SPIRV_DEBUG)
  --slagc FILE      judge this `slagc`, and `slagd` next to it, instead of upstream (SLAGC)
  --upstream DIR    folder with the released `slangc`, `slangi`, and `slangd` (SLANG_BIN)
  --source DIR      clone of shader-slang/slang                       (SLANG_SOURCE)
  --spec DIR        clone of shader-slang/spec                        (SLANG_SPEC)
  --work DIR        folder for copies and stored answers (target/conformance)
  --data DIR        folder with the ledger (conformance)
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = Options::parse(&args).and_then(|options| options.execute());
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}

#[derive(Clone)]
struct Options {
    command: String,
    text: Option<String>,
    kind: Option<Kind>,
    index: Option<usize>,
    state: Option<State>,
    sample: Option<usize>,
    is_verbose: bool,
    is_ledger_only: bool,
    texts: Option<PathBuf>,
    jobs: usize,
    limit: Duration,
    target_run: Option<PathBuf>,
    is_beside: bool,
    metal_run: Option<PathBuf>,
    vulkan_run: Option<PathBuf>,
    vulkan_drivers: Vec<PathBuf>,
    direct3d_run: Option<PathBuf>,
    direct3d_adapters: Vec<PathBuf>,
    spirv_debug: Option<PathBuf>,
    slagc: Option<PathBuf>,
    upstream: Option<PathBuf>,
    source: Option<PathBuf>,
    spec: Option<PathBuf>,
    work: PathBuf,
    data: PathBuf,
}

/// The revisions and the counts that the ledger must match.
struct Pinned {
    slang: String,
    spec: String,
    tests: usize,
    examples: usize,
}

/// The programs run in another folder than this one.
fn absolute(path: impl AsRef<Path>) -> Result<PathBuf, String> {
    std::path::absolute(path).map_err(|error| error.to_string())
}

impl Options {
    fn parse(args: &[String]) -> Result<Self, String> {
        let from_env = |name: &str| std::env::var_os(name).map(PathBuf::from);
        let several = |name: &str| {
            let all = std::env::var_os(name).unwrap_or_default();
            // Without a value there is one empty path.
            let paths = std::env::split_paths(&all).filter(|path| !path.as_os_str().is_empty());
            paths.collect()
        };
        let mut options = Options {
            command: args.first().cloned().ok_or(USAGE)?,
            text: None,
            kind: None,
            index: None,
            state: None,
            sample: None,
            is_verbose: false,
            is_ledger_only: false,
            texts: None,
            jobs: 4,
            // This only finds what hangs. A driver that computes on the processor can need a minute when the machine does other things.
            limit: Duration::from_secs(300),
            target_run: from_env("TARGET_RUN"),
            is_beside: false,
            metal_run: from_env("METAL_RUN"),
            vulkan_run: from_env("VULKAN_RUN"),
            vulkan_drivers: several("VULKAN_DRIVER"),
            direct3d_run: from_env("DIRECT3D_RUN"),
            direct3d_adapters: several("DIRECT3D_ADAPTER"),
            spirv_debug: from_env("SPIRV_DEBUG"),
            slagc: from_env("SLAGC"),
            upstream: from_env("SLANG_BIN"),
            source: from_env("SLANG_SOURCE"),
            spec: from_env("SLANG_SPEC"),
            work: "target/conformance".into(),
            data: "conformance".into(),
        };
        let mut rest = args[1..].iter();
        while let Some(arg) = rest.next() {
            let mut value = || rest.next().ok_or(format!("`{arg}` needs a value"));
            let number = |text: &String| {
                text.parse::<usize>()
                    .map_err(|_| format!("`{arg}` needs a number, not `{text}`"))
            };
            match arg.as_str() {
                "--kind" => {
                    let id = value()?;
                    options.kind = Some(Kind::parse(id).ok_or(format!("unknown kind `{id}`"))?);
                }
                "--state" => {
                    let name = value()?;
                    let state = State::parse(name).ok_or(format!("unknown state `{name}`"))?;
                    options.state = Some(state);
                }
                "--index" => options.index = Some(number(value()?)?),
                "--sample" => options.sample = Some(number(value()?)?),
                "--jobs" => options.jobs = number(value()?)?,
                "--timeout" => options.limit = Duration::from_secs(number(value()?)? as u64),
                "--verbose" | "-v" => options.is_verbose = true,
                "--ledger-only" => options.is_ledger_only = true,
                "--texts" => options.texts = Some(value()?.into()),
                "--target-run" => options.target_run = Some(value()?.into()),
                "--stand-in" => options.is_beside = true,
                "--metal-run" => options.metal_run = Some(value()?.into()),
                "--vulkan-run" => options.vulkan_run = Some(value()?.into()),
                "--vulkan-driver" => options.vulkan_drivers.push(value()?.into()),
                "--direct3d-run" => options.direct3d_run = Some(value()?.into()),
                "--direct3d-adapter" => options.direct3d_adapters.push(value()?.into()),
                "--spirv-debug" => options.spirv_debug = Some(value()?.into()),
                "--slagc" => options.slagc = Some(value()?.into()),
                "--upstream" => options.upstream = Some(value()?.into()),
                "--source" => options.source = Some(value()?.into()),
                "--spec" => options.spec = Some(value()?.into()),
                "--work" => options.work = value()?.into(),
                "--data" => options.data = value()?.into(),
                _ if arg.starts_with('-') || options.text.is_some() => {
                    return Err(format!("unknown argument `{arg}`\n\n{USAGE}"));
                }
                _ => options.text = Some(arg.clone()),
            }
        }
        Ok(options)
    }

    fn execute(&self) -> Result<bool, String> {
        match self.command.as_str() {
            "run" => self.run(),
            "update" => self.update(),
            "compare" => self.compare(),
            "rules" => self.rules(),
            "check" => self.check(),
            "expect" => self.expect(),
            "passes" => self.passes(),
            "jobs" => self.jobs(),
            "summary" => {
                print!("{}", report::summary(&self.read_ledger()?));
                Ok(true)
            }
            "list" => {
                let tests = self.tests()?;
                for test in self.select(&tests, &self.read_ledger()?) {
                    println!("{}", report::describe(test));
                }
                Ok(true)
            }
            // The runner starts this one itself, and the module `host` describes the file.
            "host" => {
                let file = self.text.as_ref().ok_or(USAGE)?;
                let text = fs::read_to_string(file).map_err(|error| format!("{file}: {error}"))?;
                let kernel = host::Kernel::parse(&text).ok_or(format!("{file}: cannot read it"))?;
                host::run(&kernel).map(|()| true)
            }
            _ => Err(USAGE.into()),
        }
    }

    /// Prints what the compute tests run with, for tools that run other programs in their place.
    fn jobs(&self) -> Result<bool, String> {
        let missing = "`--source` or SLANG_SOURCE is needed";
        let root = self.source.as_ref().ok_or(missing)?;
        for test in work::tests(root)? {
            if !matches!(test.kind, Kind::ComputeCpu | Kind::ComputeGpu) {
                continue;
            }
            let options = job::options(&test.directive, &test.path)?;
            if options.pipeline != Pipeline::Compute {
                continue;
            }
            let path = root.join(&test.path);
            let source = fs::read(&path).map_err(|error| format!("{}: {error}", test.path))?;
            let inputs = test_input::parse(&String::from_utf8_lossy(&source));
            // The ledger says why a test has none.
            if let Ok(text) = inputs.and_then(|inputs| job::print(&options, &inputs)) {
                print!("test {}\n{text}", test.path);
            }
        }
        Ok(true)
    }

    fn side(&self) -> Side {
        if self.slagc.is_some() {
            Side::Slag
        } else {
            Side::Upstream
        }
    }

    fn read(&self, name: &str) -> Result<String, String> {
        let path = self.data.join(name);
        fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))
    }

    fn write(&self, name: &str, text: &str) -> Result<(), String> {
        let path = self.data.join(name);
        fs::write(&path, text).map_err(|error| format!("{}: {error}", path.display()))
    }

    fn pinned(&self) -> Result<Pinned, String> {
        let text = self.read("pinned.tsv")?;
        let value = |name: &str| {
            let mut rows = text.lines().filter_map(|line| line.split_once('\t'));
            let found = rows.find(|(key, _)| *key == name);
            found
                .map(|(_, value)| value)
                .ok_or(format!("pinned.tsv has no `{name}`"))
        };
        let count = |name: &str| {
            value(name)?
                .parse()
                .map_err(|_| format!("`{name}` in pinned.tsv is not a number"))
        };
        Ok(Pinned {
            slang: value("slang")?.into(),
            spec: value("spec")?.into(),
            tests: count("tests")?,
            examples: count("examples")?,
        })
    }

    /// A ledger that does not exist yet is empty.
    fn read_ledger(&self) -> Result<Ledger, String> {
        match self.data.join("ledger.tsv").exists() {
            true => Ledger::parse(&self.read("ledger.tsv")?),
            false => Ok(Ledger::default()),
        }
    }

    /// Returns the copy of upstream's tests that belongs to the current subject.
    ///
    /// Each subject has its own copy, because both write modules with the same names.
    fn root(&self) -> Result<PathBuf, String> {
        let work = absolute(&self.work)?;
        let revision = self.pinned()?.slang;
        let root = work.join(format!(
            "{}-{}",
            self.side().name(),
            revision.get(..12).unwrap_or(&revision)
        ));
        if !root.exists() {
            let source = self
                .source
                .as_ref()
                .ok_or("`--source` or SLANG_SOURCE is needed once")?;
            work::unpack(source, &revision, &["tests", "docs/generated/tests"], &root)?;
        }
        Ok(root)
    }

    /// The folder for the files that a compiler writes.
    ///
    /// Both sides give them the same names, and a stored answer of upstream only counts with upstream's own files.
    fn scratch(&self) -> PathBuf {
        self.work.join("scratch").join(self.side().name())
    }

    /// Lists every test line and every example of the specification.
    fn tests(&self) -> Result<Vec<Test>, String> {
        let root = self.root()?;
        let mut tests = self.examples(&root)?;
        tests.extend(work::tests(&root)?);
        Ok(tests)
    }

    fn examples(&self, root: &Path) -> Result<Vec<Test>, String> {
        let revision = self.pinned()?.spec;
        let folder = self
            .work
            .join(format!("spec-{}", revision.get(..12).unwrap_or(&revision)));
        if !folder.exists() {
            let source = self
                .spec
                .as_ref()
                .ok_or("`--spec` or SLANG_SPEC is needed once")?;
            work::unpack(source, &revision, &["specification"], &folder)?;
        }
        let fail = |error: std::io::Error| format!("{}: {error}", folder.display());
        let mut names = Vec::new();
        for entry in fs::read_dir(folder.join("specification")).map_err(fail)? {
            let name = entry
                .map_err(fail)?
                .file_name()
                .to_string_lossy()
                .into_owned();
            if name.ends_with(".md") && name != "README.md" {
                names.push(name);
            }
        }
        names.sort();
        fs::create_dir_all(root.join("spec-examples")).map_err(fail)?;
        let mut tests = Vec::new();
        for name in names {
            let text =
                fs::read_to_string(folder.join("specification").join(&name)).map_err(fail)?;
            for example in work::examples(&text) {
                let test = Test {
                    path: format!("specification/{name}"),
                    kind: Kind::Spec,
                    hash: work::content_hash(example.code.as_bytes()),
                    directive: Directive {
                        index: example.index,
                        line: example.line,
                        command: "SPEC".into(),
                        options: Vec::new(),
                        args: Vec::new(),
                        is_ignored: false,
                    },
                };
                let file = root.join(runner::example_file(&test));
                if !file.exists() {
                    fs::write(file, example.code).map_err(fail)?;
                }
                tests.push(test);
            }
        }
        Ok(tests)
    }

    fn select<'a>(&self, tests: &'a [Test], ledger: &Ledger) -> Vec<&'a Test> {
        let is_wanted = |test: &&Test| {
            let has_state = |state: State| {
                let row = ledger.rows.get(&(test.path.clone(), test.directive.index));
                row.is_some_and(|row| {
                    row.cells(self.side())
                        .iter()
                        .any(|cell| cell.state == state)
                })
            };
            self.text
                .as_ref()
                .is_none_or(|text| test.path.contains(text))
                && self.kind.is_none_or(|kind| test.kind == kind)
                && self.index.is_none_or(|index| test.directive.index == index)
                && self.state.is_none_or(has_state)
        };
        let mut selected: Vec<&Test> = tests.iter().filter(is_wanted).collect();
        if let Some(count) = self.sample
            && count < selected.len()
        {
            // The order of the hashes spreads the sample and stays the same for every run.
            let order = |test: &&Test| {
                work::digest(format!("{}#{}", test.path, test.directive.index).as_bytes())
            };
            selected.sort_by_key(order);
            selected.truncate(count);
            selected
                .sort_by(|a, b| (&a.path, a.directive.index).cmp(&(&b.path, b.directive.index)));
        }
        selected
    }

    fn lab(&self) -> Result<Lab, String> {
        let root = self.root()?;
        let work = absolute(&self.work)?;
        let scratch = absolute(self.scratch())?;
        fs::create_dir_all(&scratch).map_err(|error| error.to_string())?;
        let subject = match &self.slagc {
            Some(slagc) => Subject {
                side: Side::Slag,
                slangc: absolute(slagc)?,
                root,
                limit: self.limit,
                cache: None,
                identity: String::new(),
            },
            None => {
                let folder = self
                    .upstream
                    .as_ref()
                    .ok_or("`--upstream`, SLANG_BIN, or `--slagc` is needed")?;
                let slangc = folder.join("slangc");
                let slangc = absolute(slangc)?;
                let version = process::run(&slangc, &["-v".into()], &root, self.limit)
                    .map_err(|error| format!("{}: {error}", slangc.display()))?;
                let version = version.stdout_text() + &version.stderr_text();
                Subject {
                    side: Side::Upstream,
                    slangc,
                    limit: self.limit,
                    cache: Some(Cache {
                        directory: work.join("answers"),
                    }),
                    identity: format!("{} {}", version.trim(), self.pinned()?.slang),
                    root,
                }
            }
        };
        Ok(Lab {
            runners: self.runners()?,
            not_on_virtual: self.not_on_virtual()?,
            spirv_debug: self.spirv_debug.as_deref().map(absolute).transpose()?,
            subject,
            scratch,
            expectations: self.read_expectations()?,
            rewrites: self.read_rewrites()?,
            ledger: self.read_ledger()?,
            is_verbose: self.is_verbose,
        })
    }

    /// Finds out which GPUs can run shaders.
    fn runners(&self) -> Result<Vec<Runner>, String> {
        let mut runners = Vec::new();
        if let Some(program) = &self.metal_run {
            runners.push(Runner::on(Machine::Metal, absolute(program)?, None)?);
        }
        for (machine, program, devices) in [
            (Machine::Vulkan, &self.vulkan_run, &self.vulkan_drivers),
            (
                Machine::Direct3d,
                &self.direct3d_run,
                &self.direct3d_adapters,
            ),
        ] {
            let Some(program) = program else { continue };
            let program = absolute(program)?;
            let mut devices: Vec<_> = devices.iter().map(Some).collect();
            if devices.is_empty() {
                devices.push(None);
            }
            for device in devices {
                // The name of a library without a folder is one that the system finds, and adapters have no folder.
                let device = match device {
                    Some(path) if path.components().count() > 1 => Some(absolute(path)?),
                    other => other.cloned(),
                };
                let runner = Runner::on(machine, program.clone(), device.as_deref())?;
                if runners.iter().any(|one| one.method == runner.method) {
                    let error = "two devices would give results for the same column";
                    return Err(format!("{error}, `{}`", runner.method));
                }
                runners.push(runner);
            }
        }
        Ok(runners)
    }

    /// Judges the selected lines, after the lines that write modules for them.
    fn judge(
        &self,
        lab: &Lab,
        tests: &[Test],
        report: impl FnMut(&Test, Vec<Outcome>),
    ) -> Result<(), String> {
        let selected = self.select(tests, &lab.ledger);
        if selected.is_empty() {
            return Err("no line matches the selection".into());
        }
        let is_wanted = |test: &Test| {
            // The stored answers of upstream make it cheap to prepare everything.
            lab.subject.side == Side::Upstream || selected.iter().any(|one| one.path == test.path)
        };
        runner::prepare(lab, tests, self.jobs, is_wanted);
        runner::run_all(lab, &selected, self.jobs, report);
        Ok(())
    }

    fn run(&self) -> Result<bool, String> {
        let lab = self.lab()?;
        let tests = self.tests()?;
        let mut tally = report::Tally::default();
        self.judge(&lab, &tests, |test, outcomes| {
            for outcome in &outcomes {
                print!(
                    "{}",
                    report::outcome(test, outcome, &lab.subject.root, self.is_verbose)
                );
                tally.add(outcome);
            }
        })?;
        print!("{}", tally.print());
        Ok(tally.failures() == 0)
    }

    /// Runs the programs as the passes leave them for each target.
    fn passes(&self) -> Result<bool, String> {
        if self.side() != Side::Slag {
            return Err("`passes` needs `--slagc`".into());
        }
        let program = self.target_run.as_ref();
        let program = program.ok_or("`--target-run` or TARGET_RUN is needed")?;
        // A GPU has no part in this.
        let options = Options {
            kind: Some(Kind::ComputeGpu),
            metal_run: None,
            vulkan_run: None,
            direct3d_run: None,
            ..self.clone()
        };
        let lab = options.lab()?;
        let tests = options.tests()?;
        let selected = options.select(&tests, &lab.ledger);
        let is_wanted = |test: &Test| selected.iter().any(|one| one.path == test.path);
        runner::prepare(&lab, &tests, self.jobs, is_wanted);
        let folder = absolute(self.data.join("../crates/slag/tests/programs"))?;
        let mut programs = passes::programs(&folder)?;
        let is_whole = self.text.is_none() && self.index.is_none() && self.sample.is_none();
        let text = self.text.as_deref().unwrap_or_default();
        programs.retain(|one| one.name.contains(text) && self.sample.is_none());
        let way = passes::Way {
            program: absolute(program)?,
            is_beside: self.is_beside,
            jobs: self.jobs,
        };
        let runs = lab.passes(&way, &selected, &programs)?;
        if runs.is_empty() {
            return Err("no program matches the selection".into());
        }
        let known = passes::parse(&self.read("passes.tsv")?)?;
        let reasons = ledger::reason_ids(&self.read("reasons.md")?);
        let (text, is_good) = passes::report(&runs, &known, &reasons, is_whole);
        print!("{text}");
        let few = if is_whole {
            passes::enough(&runs)
        } else {
            Vec::new()
        };
        for line in &few {
            println!("{line}");
        }
        Ok(is_good && few.is_empty())
    }

    /// The options for the text lines of upstream, and those for the same lines of slag.
    fn both_sides(&self) -> Result<(Options, Options), String> {
        if self.side() != Side::Slag {
            return Err(format!("`{}` needs `--slagc`", self.command));
        }
        let upstream = Options {
            slagc: None,
            is_verbose: true,
            kind: Some(Kind::Text),
            ..self.clone()
        };
        let slag = Options {
            slagc: self.slagc.clone(),
            ..upstream.clone()
        };
        Ok((upstream, slag))
    }

    /// Tries the rules that replace those of upstream's tests on the output of both compilers.
    fn rules(&self) -> Result<bool, String> {
        let (upstream, slag) = self.both_sides()?;
        let lab = slag.lab()?;
        let tests = slag.tests()?;
        let ledger = self.read_ledger()?;
        let mut faults: Vec<String> = Vec::new();
        for (path, test) in lab.rewrites.tests() {
            let lines = tests.iter().filter(|one| one.path == *path);
            let source = fs::read(lab.subject.root.join(path)).unwrap_or_default();
            let source = String::from_utf8_lossy(&source);
            for edit in &test.edits {
                let is_used = lines.clone().any(|one| {
                    let prefix = one.directive.option("filecheck").unwrap_or_default();
                    !prefix.is_empty() && edit.replaces(&source, prefix)
                });
                if !is_used {
                    faults.push(format!("{path}: no rule stands on line {}", edit.lines.0));
                }
            }
        }
        let lines: Vec<Test> = tests
            .iter()
            .filter(|test| lab.rewrites.tests().any(|(path, _)| *path == test.path))
            .cloned()
            .collect();
        let mut count = 0;
        let mut needed: BTreeMap<Key, bool> = BTreeMap::new();
        for (side, options) in [("upstream", &upstream), ("slag", &slag)] {
            let lab = options.lab()?;
            options.judge(&lab, &lines, |test, outcomes| {
                let Some(outcome) = outcomes.first() else {
                    return;
                };
                let source = fs::read(lab.subject.root.join(&test.path)).unwrap_or_default();
                let source = String::from_utf8_lossy(&source);
                let prefix = test.directive.option("filecheck").unwrap_or_default();
                let name = format!("{}:{}", test.path, test.directive.line);
                let new = match lab.rewrites.source(&test.path, &test.hash, &source, prefix) {
                    None => return,
                    Some(Err(error)) => return faults.push(format!("{name}: {error}")),
                    Some(Ok(new)) => new,
                };
                // Nothing can be said about code that slag refuses to make, or that is out of scope.
                let is_judged = matches!(outcome.state(), Some(State::Pass | State::Fail));
                if side == "slag" && !is_judged {
                    return;
                }
                count += 1;
                if let Err(error) = judge::file_check(&new, prefix, &outcome.actual) {
                    // Lines share a prefix, and the ledger may accept that slag differs in only some of them.
                    let key = (test.path.clone(), test.directive.index);
                    if side == "slag" && ledger.has_known_difference(&key) {
                        return;
                    }
                    return faults.push(format!("{name}: does not hold for {side}: {error}"));
                }
                let edits = lab.rewrites.tests().find(|(path, _)| **path == test.path);
                let edits = edits.map_or(&[][..], |(_, test)| &test.edits);
                if let Some(line) = rewrite::weak_rule(edits, &new, prefix, &outcome.actual) {
                    faults.push(format!(
                        "{name}: rule {line} says nothing about {side}, because it fits almost any output"
                    ));
                }
                if side == "slag" {
                    let fails = judge::file_check(&source, prefix, &outcome.actual).is_err();
                    *needed.entry((test.path.clone(), 0)).or_default() |= fails;
                }
            })?;
        }
        for ((path, _), is_needed) in needed {
            if !is_needed {
                faults.push(format!("{path}: slag fulfils the rules of the test itself"));
            }
        }
        for fault in &faults {
            println!("{fault}");
        }
        println!("{count} outputs, {} faults", faults.len());
        Ok(faults.is_empty())
    }

    /// Runs both compilers on the lines that slag fails, and shows what each missing rule meant.
    fn compare(&self) -> Result<bool, String> {
        let (upstream, slag) = self.both_sides()?;
        let lab = slag.lab()?;
        let tests = slag.tests()?;
        let mut failed: BTreeMap<Key, String> = BTreeMap::new();
        slag.judge(&lab, &tests, |test, outcomes| {
            for outcome in outcomes {
                if outcome.state() == Some(State::Fail) {
                    failed.insert((test.path.clone(), test.directive.index), outcome.actual);
                }
            }
        })?;
        let other = upstream.lab()?;
        let is_failed =
            |test: &Test| failed.contains_key(&(test.path.clone(), test.directive.index));
        let lines: Vec<Test> = tests
            .iter()
            .filter(|test| is_failed(test))
            .cloned()
            .collect();
        if let Some(folder) = &self.texts {
            fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        }
        let mut stored = Ok(());
        upstream.judge(&other, &lines, |test, outcomes| {
            let key = (test.path.clone(), test.directive.index);
            let (Some(outcome), Some(text)) = (outcomes.first(), failed.get(&key)) else {
                return;
            };
            let source = fs::read(lab.subject.root.join(&test.path)).unwrap_or_default();
            let source = String::from_utf8_lossy(&source);
            let prefix = test.directive.option("filecheck").unwrap_or_default();
            let new = lab.rewrites.source(&test.path, &test.hash, &source, prefix);
            let source = new.and_then(Result::ok).unwrap_or(source.into());
            let gaps = compare::gaps(&source, prefix, &outcome.actual, text);
            println!("{}", report::describe(test));
            println!("{}", compare::describe(&gaps));
            if let Some(folder) = &self.texts {
                let name = format!("{}.{}", test.path.replace('/', "--"), test.directive.index);
                for (side, text) in [("upstream", &outcome.actual), ("slag", text)] {
                    let written = fs::write(folder.join(format!("{name}.{side}")), text);
                    stored = stored
                        .clone()
                        .and(written.map_err(|error| error.to_string()));
                }
            }
        })?;
        stored.map(|()| failed.is_empty())
    }

    fn update(&self) -> Result<bool, String> {
        let lab = self.lab()?;
        let tests = self.tests()?;
        let mut ledger = self.fill(&lab.ledger, &tests, &lab.subject.root)?;
        let mut tally = report::Tally::default();
        let side = self.side();
        self.judge(&lab, &tests, |test, outcomes| {
            let Some(row) = ledger
                .rows
                .get_mut(&(test.path.clone(), test.directive.index))
            else {
                return;
            };
            let old = std::mem::take(row.cells_mut(side));
            for outcome in &outcomes {
                tally.add(outcome);
                let before = old.iter().find(|cell| cell.method == outcome.method);
                row.cells_mut(side)
                    .push(ledger::merge(before, outcome.method, &outcome.verdict));
            }
            // A run without the GPU says nothing about what a run with it has found out.
            // A cell that no run has reached only stands for the methods that this one has named.
            let is_kept = |cell: &ledger::Cell| {
                cell.reason.as_deref() != Some(ledger::NOT_RUN)
                    && outcomes.iter().all(|o| o.method != cell.method)
            };
            row.cells_mut(side).extend(old.into_iter().filter(is_kept));
        })?;
        self.write("ledger.tsv", &ledger.print())?;
        print!("{}", tally.print());
        Ok(true)
    }

    /// Gives every line of the pinned revision a row, and removes the rows of lines that are gone.
    fn fill(&self, old: &Ledger, tests: &[Test], root: &Path) -> Result<Ledger, String> {
        let mut ledger = Ledger::default();
        for test in tests {
            let key = (test.path.clone(), test.directive.index);
            let mut row = Row {
                kind: test.kind,
                hash: test.hash.clone(),
                upstream: Vec::new(),
                slag: Vec::new(),
            };
            // The states of a line that changed say nothing about the new line.
            if let Some(old) = old.rows.get(&key).filter(|old| old.hash == test.hash) {
                row.upstream = old.upstream.clone();
                row.slag = old.slag.clone();
            }
            let source = fs::read(root.join(&test.path)).unwrap_or_default();
            let cells = |side: Side, state: State, reason: &str| {
                let methods = runner::methods(test.kind, side).iter();
                let cell = |name: &&str| ledger::Cell::new(name, state, Some(reason));
                methods.map(cell).collect()
            };
            let excluded = scope::out_of_slag(test, &String::from_utf8_lossy(&source));
            let is_unset = row.slag.iter().all(|cell| cell.state == State::OutOfScope);
            // The rules of the scope decide alone what is out of it, so a changed rule also changes old rows.
            if let Some(reason) = excluded {
                row.slag = cells(Side::Slag, State::OutOfScope, reason);
            } else if is_unset {
                row.slag = cells(Side::Slag, State::Undecided, ledger::NOT_RUN);
            }
            if row.upstream.is_empty() {
                row.upstream = cells(Side::Upstream, State::Undecided, ledger::NOT_RUN);
            }
            ledger.rows.insert(key, row);
        }
        Ok(ledger)
    }

    fn check(&self) -> Result<bool, String> {
        let pinned = self.pinned()?;
        let ledger = self.read_ledger()?;
        let tests = self.tests()?;
        let reasons = ledger::reason_ids(&self.read("reasons.md")?);
        let mut problems = report::structure(&ledger, &tests, &reasons);
        let examples = tests.iter().filter(|test| test.kind == Kind::Spec).count();
        for (name, found, wanted) in [
            ("test lines", tests.len() - examples, pinned.tests),
            ("examples", examples, pinned.examples),
        ] {
            if found != wanted {
                problems.push(format!(
                    "the revision has {found} {name}, but {wanted} are pinned"
                ));
            }
        }
        for path in self.not_on_virtual()? {
            if !tests.iter().any(|test| test.path == path) {
                problems.push(format!("`virtual-gpu.txt` names {path}, which is no test"));
            }
        }
        if !self.is_ledger_only {
            let lab = self.lab()?;
            let side = self.side();
            let mut tally = report::Tally::default();
            self.judge(&lab, &tests, |test, outcomes| {
                let row = ledger.rows.get(&(test.path.clone(), test.directive.index));
                for outcome in &outcomes {
                    tally.add(outcome);
                    let cells = row.map(|row| row.cells(side)).unwrap_or_default();
                    let old = cells.iter().find(|cell| cell.method == outcome.method);
                    let state = outcome.state();
                    if state.is_some_and(|state| ledger::is_news(old, state)) {
                        if state != Some(State::Pass) {
                            print!(
                                "{}",
                                report::outcome(test, outcome, &lab.subject.root, false)
                            );
                        }
                        let before = match old.map(|old| old.state) {
                            Some(State::Pass) => "does not pass any more",
                            Some(State::KnownDifference) => {
                                "passes, so `update` has to take the difference out of the ledger"
                            }
                            _ => "fails, and the ledger does not say why",
                        };
                        problems.push(format!(
                            "{} {} {} {before}",
                            test.path, test.directive.index, outcome.method
                        ));
                    }
                }
            })?;
            print!("{}", tally.print());
        }
        for problem in &problems {
            println!("{problem}");
        }
        println!("{} problems in {} rows", problems.len(), ledger.rows.len());
        Ok(problems.is_empty())
    }

    /// Rebuilds the translated expectations from the lines that upstream passes by their wording.
    fn expect(&self) -> Result<bool, String> {
        if self.side() != Side::Upstream {
            return Err("the expectations come from upstream, so `--slagc` does not fit".into());
        }
        let lab = self.lab()?;
        let mut tests = self.tests()?;
        // Only the lines that are judged by their diagnostics have any.
        tests.retain(|test| matches!(test.kind, Kind::Diag | Kind::Other));
        let mut expectations = lab.expectations.clone();
        self.judge(&lab, &tests, |test, outcomes| {
            for outcome in outcomes {
                if let Some(translation) = outcome.translation
                    && matches!(outcome.verdict, Verdict::Decided(State::Pass, _))
                {
                    let key = (test.path.clone(), test.directive.index);
                    expectations.insert(key, translation);
                }
            }
        })?;
        self.write("diagnostics.tsv", &print_expectations(&expectations))?;
        let count: usize = expectations.values().map(Vec::len).sum();
        println!("{count} annotations in {} lines", expectations.len());
        Ok(true)
    }

    fn read_rewrites(&self) -> Result<Rewrites, String> {
        match self.data.join("rules.txt").exists() {
            true => Rewrites::parse(&self.read("rules.txt")?),
            false => Ok(Rewrites::default()),
        }
    }

    /// Reads the paths of the tests that the GPU of a virtual Mac gets wrong.
    fn not_on_virtual(&self) -> Result<BTreeSet<String>, String> {
        let text = self.read("virtual-gpu.txt")?;
        let lines = text.lines().filter(|line| !line.starts_with('#'));
        Ok(lines.map(str::to_string).collect())
    }

    fn read_expectations(&self) -> Result<BTreeMap<Key, Vec<Expectation>>, String> {
        match self.data.join("diagnostics.tsv").exists() {
            true => parse_expectations(&self.read("diagnostics.tsv")?),
            false => Ok(BTreeMap::new()),
        }
    }
}

const EXPECTATIONS_HEADER: &str = "path\tindex\tseverity\tcode\tposition";

/// A line that expects no diagnostic gets a row with the severity `none`, so that it differs from an unknown line.
fn print_expectations(expectations: &BTreeMap<Key, Vec<Expectation>>) -> String {
    let mut text = format!("{EXPECTATIONS_HEADER}\n");
    for ((path, index), expected) in expectations {
        if expected.is_empty() {
            text += &format!("{path}\t{index}\tnone\t-\t-\n");
        }
        for expectation in expected {
            text += &format!("{path}\t{index}\t{}\n", expectation.describe());
        }
    }
    text
}

fn parse_expectations(text: &str) -> Result<BTreeMap<Key, Vec<Expectation>>, String> {
    let mut expectations: BTreeMap<Key, Vec<Expectation>> = BTreeMap::new();
    for (number, line) in (1..).zip(text.lines()).skip(1) {
        let parse = || {
            let mut fields = line.splitn(3, '\t');
            let key = (fields.next()?.to_string(), fields.next()?.parse().ok()?);
            Some((key, Expectation::parse(fields.next()?)?))
        };
        let (key, expectation) =
            parse().ok_or(format!("diagnostics.tsv line {number}: cannot read it"))?;
        let expected = expectations.entry(key).or_default();
        if expectation.severity != "none" {
            expected.push(expectation);
        }
    }
    Ok(expectations)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_expectations() {
        let text = format!(
            "{EXPECTATIONS_HEADER}\na\t0\terror\tE1\t1:2-1:3\na\t0\tnote\t-\t-\nb\t1\tnone\t-\t-\n"
        );
        let expectations = parse_expectations(&text).unwrap();
        assert_eq!(expectations[&("a".to_string(), 0)].len(), 2);
        assert_eq!(expectations[&("b".to_string(), 1)], []);
        assert_eq!(print_expectations(&expectations), text);
        assert!(parse_expectations("x\nbad").is_err());
    }

    #[test]
    fn reads_options() {
        let parse =
            |text: &str| Options::parse(&text.split(' ').map(str::to_string).collect::<Vec<_>>());
        let options =
            parse("run --kind diag --index 2 generics -v").unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((options.kind, options.index), (Some(Kind::Diag), Some(2)));
        assert_eq!(options.text.as_deref(), Some("generics"));
        assert!(options.is_verbose);
        assert!(parse("run --kind nothing").is_err());
        assert!(parse("run a b").is_err());
        // One side must never judge the files of the other one.
        let scratch = |text: &str| parse(text).ok().map(|options| options.scratch());
        assert_ne!(scratch("run --upstream x"), scratch("run --slagc x"));
    }
}
