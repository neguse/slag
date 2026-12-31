//! Runs what the passes leave for every target, and compares the values with the expected ones.
//!
//! The passes change a program step by step until an emitter can write it for its target.
//! A pass that breaks a value is otherwise only seen by the compiler of the target or on a GPU.
//! Here `target-run`, an example of the crate `slag-passes`, runs the program right before the emitter gets it.
//! `slagc -mono-ir` writes what the passes start from, so the front half of the compiler has no part in this run.
//!
//! The programs are upstream's compute tests, and those in `crates/slag/tests/programs`, which print what they compute.
//! `passes.tsv` names each program that gives other values or that cannot run here, for which targets, and why.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::bind::Machine;
use crate::compute::Obstacle;
use crate::gpu::{self, Runner};
use crate::job::{self, Pipeline};
use crate::judge;
use crate::ledger::{Key, State, Verdict};
use crate::process::{self, Exit, Output};
use crate::runner::{self, Lab, Outcome};
use crate::test_input;
use crate::work::Test;

/// The exit code of `target-run` when the passes refuse a program.
const REFUSED: i32 = 5;
/// The exit code of `target-run` for what it does not know.
const LACKING: i32 = 4;

/// A target, as `slagc` calls it, as the macros of upstream's tests call it, and the machine whose bindings it has.
struct Target {
    name: &'static str,
    define: &'static str,
    machine: Machine,
    /// Fewer programs than this with the expected values mean that something no longer runs here at all.
    least: usize,
}

const TARGETS: [Target; 6] = [
    Target::new("spirv", "vk", Machine::Vulkan, 1000),
    Target::new("glsl", "glsl", Machine::Vulkan, 900),
    Target::new("wgsl", "wgpu", Machine::Vulkan, 300),
    Target::new("hlsl", "dx11", Machine::Direct3d, 800),
    Target::new("dxil", "dx12", Machine::Direct3d, 800),
    Target::new("metal", "metal", Machine::Metal, 650),
];

impl Target {
    const fn new(
        name: &'static str,
        define: &'static str,
        machine: Machine,
        least: usize,
    ) -> Target {
        Target {
            name,
            define,
            machine,
            least,
        }
    }
}

/// What came out for one program and one target.
#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    Same,
    /// The test says nothing about this target, or nothing at all. The run in place of the target gives the same values.
    Beside,
    /// Other values, or none because the compiler or the run has failed.
    Differs(String),
    /// The program that runs the passes does not know something. That says nothing about the passes.
    Cannot(String),
    /// The compiler refuses the program for this target.
    Refused,
}

/// How the values compare with those of the run in place of the target, which has no passes.
#[derive(Clone, Debug, PartialEq)]
pub enum Beside {
    Same,
    Differs(String),
    /// One of the two gives no values. The text says why.
    Nothing(String),
}

pub struct Run {
    pub key: Key,
    pub target: &'static str,
    pub found: Found,
    pub beside: Option<Beside>,
    pub commands: Vec<String>,
}

/// A program of our own, which prints what it computes.
pub struct Program {
    pub name: String,
    pub source: PathBuf,
    pub expected: PathBuf,
}

pub fn programs(folder: &Path) -> Result<Vec<Program>, String> {
    let fail = |error: std::io::Error| format!("{}: {error}", folder.display());
    let mut all = Vec::new();
    for entry in fs::read_dir(folder).map_err(fail)? {
        let source = entry.map_err(fail)?.path();
        let expected = source.with_extension("txt");
        if source == expected || !source.is_file() || !expected.exists() {
            continue;
        }
        let stem = source.file_stem().unwrap_or_default().to_string_lossy();
        all.push(Program {
            name: format!("programs/{stem}"),
            source,
            expected,
        });
    }
    all.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(all)
}

/// What the runs need besides the lab.
pub struct Way {
    /// `target-run`.
    pub program: PathBuf,
    /// Also runs every program in place of its target, to see where the two ways differ.
    pub is_beside: bool,
    pub jobs: usize,
}

impl Lab {
    pub fn passes(
        &self,
        way: &Way,
        tests: &[&Test],
        programs: &[Program],
    ) -> Result<Vec<Run>, String> {
        // The lines of a file and the targets of a line write the same helper files.
        let groups: Vec<&[&Test]> = tests.chunk_by(|a, b| a.path == b.path).collect();
        let of_tests = runner::in_parallel(way.jobs, &groups, |group| {
            let lines = group.iter().map(|test| self.passes_of_test(way, test));
            lines.collect::<Result<Vec<_>, _>>()
        });
        let of_programs = runner::in_parallel(way.jobs, programs, |program| {
            self.passes_of_program(way, program)
        });
        let mut all = Vec::new();
        for lines in of_tests {
            all.extend(lines?.into_iter().flatten());
        }
        for runs in of_programs {
            all.extend(runs?);
        }
        Ok(all)
    }

    fn passes_of_test(&self, way: &Way, test: &Test) -> Result<Vec<Run>, String> {
        let source = fs::read(self.subject.root.join(&test.path));
        let source = source.map_err(|error| format!("{}: {error}", test.path))?;
        let source = String::from_utf8_lossy(&source);
        let options = job::options(&test.directive, &test.path)?;
        if crate::scope::out_of_slag(test, &source).is_some()
            || options.pipeline != Pipeline::Compute
        {
            return Ok(Vec::new());
        }
        let key = (test.path.clone(), test.directive.index);
        let inputs =
            test_input::parse(&source).map_err(|error| format!("{}: {error}", test.path))?;
        let named = test.directive.compute_targets();
        let stages = [(options.entry.as_str(), "compute")];
        let mut runs = Vec::new();
        for target in &TARGETS {
            let names = (target.define, target.name);
            let runner = Runner::of_passes(way.program.clone(), target.machine, names);
            let answer = self.run_stages(&runner, test, &source, &options, &stages, inputs.clone());
            let mut run = Run {
                key: key.clone(),
                target: target.name,
                found: Found::Refused,
                beside: None,
                commands: Vec::new(),
            };
            match answer {
                Ok(outcome) => {
                    run.found = found(&outcome)?;
                    // The layouts and features of the other targets differ, so the expected text need not hold for them.
                    // Some tests have an empty file for it, and then any values would do.
                    let is_open = match run.found {
                        Found::Same => outcome.expected.is_empty(),
                        Found::Differs(_) => !named.contains(target.define),
                        _ => false,
                    };
                    if is_open || way.is_beside && run.found != Found::Refused {
                        let define = target.define;
                        let other = self.interpret_kernel(test, &source, &options, &inputs, define);
                        let beside = beside(&outcome, other.ok().as_ref());
                        match &beside {
                            Beside::Same if is_open => run.found = Found::Beside,
                            Beside::Differs(what) | Beside::Nothing(what)
                                if is_open && run.found == Found::Same =>
                            {
                                run.found = Found::Differs(what.clone());
                            }
                            _ => {}
                        }
                        run.beside = way.is_beside.then_some(beside);
                    }
                    run.commands = outcome.commands;
                }
                Err(Obstacle::Input(error)) => run.found = Found::Cannot(error),
                Err(Obstacle::Defect(error)) => {
                    return Err(format!("{} {} {}: {error}", key.0, key.1, target.name));
                }
            }
            runs.push(run);
        }
        Ok(runs)
    }

    fn passes_of_program(&self, way: &Way, program: &Program) -> Result<Vec<Run>, String> {
        let fail = |file: &str, error: std::io::Error| format!("{file}: {error}");
        let expected = fs::read_to_string(&program.expected)
            .map_err(|error| fail(&program.expected.to_string_lossy(), error))?;
        let source = program.source.to_string_lossy().into_owned();
        // The modules of a program lie in a folder with its name.
        let modules = program.source.with_extension("");
        let mut runs = Vec::new();
        for target in &TARGETS {
            let file = |ending: &str| {
                self.scratch_file(&format!("{}.{}{ending}", program.name, target.name))
            };
            let (code, mono, plan, work) =
                (file(".code"), file(".mono-ir"), file(".plan"), file(".job"));
            let common = [
                &source,
                "-I",
                &modules.to_string_lossy(),
                "-experimental-feature",
                "-target",
                target.name,
                "-entry",
                "main",
                "-stage",
                "compute",
            ]
            .map(str::to_string);
            // An old file would stand for a program that is refused now.
            let _ = fs::remove_file(&mono);
            let more = ["-o", &code, "-mono-ir", &mono].map(str::to_string);
            let run = self.subject.slangc([&common[..], &more[..]].concat())?;
            let mut commands = vec![run.command];
            let found = match without_run(&run.output, Path::new(&mono).exists()) {
                Some(found) => found,
                None => {
                    let text = format!("program p {mono}\ncompute j p 1 1 1\nrun j\ntext\n");
                    fs::write(&plan, text).map_err(|error| fail(&plan, error))?;
                    let args = [plan.clone()];
                    let limit = self.subject.limit;
                    let output = process::run(&way.program, &args, &self.scratch, limit)
                        .map_err(|error| fail(&way.program.to_string_lossy(), error))?;
                    commands.push(format!("{} {plan}", way.program.display()));
                    match output.exit {
                        Exit::Code(0) => {
                            let shown = output.stdout_text();
                            let (text, _) = gpu::read_text(&shown)?;
                            let text = String::from_utf8_lossy(&text).into_owned();
                            match judge::golden(&expected, &text) {
                                Ok(()) => Found::Same,
                                Err(error) => Found::Differs(error),
                            }
                        }
                        Exit::Code(LACKING) => Found::Cannot(output.stderr_text()),
                        Exit::Code(REFUSED) => Found::Refused,
                        _ => Found::Differs(judge::harness_text(&output)),
                    }
                }
            };
            let beside = match way.is_beside && matches!(found, Found::Same | Found::Differs(_)) {
                false => None,
                true => {
                    let text = "slag-job 1\nentry main\ndispatch 1 1 1\n";
                    fs::write(&work, text).map_err(|error| fail(&work, error))?;
                    let more = ["-run", &work].map(str::to_string);
                    let run = self.subject.slangc([&common[..], &more[..]].concat())?;
                    let shown = job::parse_outputs(&run.output.stdout_text());
                    Some(match (run.output.exit, shown, &found) {
                        (Exit::Code(0), Ok((text, _)), found) => {
                            let same = judge::golden(&expected, &text);
                            match (same, found) {
                                (Ok(()), Found::Same) => Beside::Same,
                                (Err(a), Found::Differs(b)) if a == *b => Beside::Same,
                                (Err(a), _) => Beside::Differs(format!("in place of it: {a}")),
                                (Ok(()), _) => Beside::Differs("only the passes differ".into()),
                            }
                        }
                        _ => Beside::Nothing(judge::harness_text(&run.output)),
                    })
                }
            };
            runs.push(Run {
                key: (program.name.clone(), 0),
                target: target.name,
                found,
                beside,
                commands,
            });
        }
        Ok(runs)
    }
}

/// What the end of the compiler says about a program, or nothing when the passes can run what it has written for them.
fn without_run(compiler: &Output, has_mono: bool) -> Option<Found> {
    if compiler.exit != Exit::Code(0) && !gpu::refuses(compiler) {
        return Some(Found::Differs(judge::harness_text(compiler)));
    }
    // Some targets cannot print. That is for the emitter to say, and the passes run all the same.
    (!has_mono).then_some(Found::Refused)
}

fn found(outcome: &Outcome) -> Result<Found, String> {
    let detail = outcome.detail.clone();
    Ok(match &outcome.verdict {
        Verdict::Decided(State::Pass, _) => Found::Same,
        Verdict::Decided(_, Some(reason)) if reason == gpu::REFUSED => Found::Refused,
        Verdict::Decided(..) => Found::Differs(detail),
        Verdict::Skipped(reason) if reason.ends_with("-feature") => Found::Cannot(detail),
        Verdict::Skipped(reason) => return Err(format!("{reason}: {detail}")),
    })
}

fn beside(passes: &Outcome, other: Option<&Outcome>) -> Beside {
    // A run that stops early has its error in place of the values and nothing expected beside it.
    let has_values = |o: &Outcome| !o.expected.is_empty() || o.state() == Some(State::Pass);
    match other {
        Some(other) if has_values(passes) && has_values(other) => {
            let is_same = passes.actual == other.actual && passes.state() == other.state();
            match is_same {
                true => Beside::Same,
                false => Beside::Differs(format!(
                    "after the passes\n{}in place of the target\n{}",
                    passes.actual, other.actual
                )),
            }
        }
        Some(other) if has_values(passes) => Beside::Nothing(other.detail.clone()),
        _ => Beside::Nothing(passes.detail.clone()),
    }
}

/// Why a program does not give the expected values for a target.
#[derive(Clone, Debug, PartialEq)]
pub struct Known {
    pub can_run: bool,
    pub reason: String,
}

const DIFFERS: &str = "differs";
const CANNOT: &str = "cannot";

/// Reads `passes.tsv`, whose lines are `<path> <index> <targets with + between them> <differs or cannot> <reason>` with tabs.
pub fn parse(text: &str) -> Result<BTreeMap<(Key, &'static str), Known>, String> {
    let mut all = BTreeMap::new();
    for line in text.lines() {
        let bad = || format!("passes.tsv has a line that says nothing: {line}");
        let [path, index, targets, how, reason] = line.split('\t').collect::<Vec<_>>()[..] else {
            return Err(bad());
        };
        let key: Key = (path.to_string(), index.parse().map_err(|_| bad())?);
        let can_run = match how {
            DIFFERS => true,
            CANNOT => false,
            _ => return Err(bad()),
        };
        for name in targets.split('+') {
            let target = TARGETS.iter().find(|target| target.name == name);
            let place = (key.clone(), target.ok_or_else(bad)?.name);
            let known = Known {
                can_run,
                reason: reason.to_string(),
            };
            if all.insert(place, known).is_some() {
                return Err(format!("passes.tsv names {path} {index} {name} twice"));
            }
        }
    }
    Ok(all)
}

/// Compares the runs with what is known about them. Gives a text for a reader, and whether everything is as it is known.
///
/// Without `is_whole`, only a part of the programs has run, so nothing is said about the others.
pub fn report(
    runs: &[Run],
    known: &BTreeMap<(Key, &'static str), Known>,
    reasons: &BTreeMap<String, String>,
    is_whole: bool,
) -> (String, bool) {
    let mut lines = Vec::new();
    let mut left: BTreeSet<_> = known.keys().cloned().collect();
    for ((key, target), known) in known {
        if !reasons.contains_key(&known.reason) {
            let (place, reason) = (format!("{} {} {target}", key.0, key.1), &known.reason);
            lines.push(format!(
                "{place}: the reason `{reason}` is not in the table"
            ));
        }
    }
    // For each target, in the order of the text below.
    let mut counts: BTreeMap<&str, [usize; 5]> = BTreeMap::new();
    for run in runs {
        let place = (run.key.clone(), run.target);
        let name = format!("{} {} {}", run.key.0, run.key.1, run.target);
        let one = known.get(&place);
        left.remove(&place);
        let count = counts.entry(run.target).or_default();
        let mut wrong = |what: String| {
            lines.push(format!("{name}: {what}"));
            lines.extend(run.commands.iter().map(|command| format!("  {command}")));
        };
        match (&run.found, one) {
            (Found::Same, None) => count[0] += 1,
            (Found::Differs(_), Some(known)) if known.can_run => count[1] += 1,
            (Found::Cannot(_), Some(known)) if !known.can_run => count[2] += 1,
            (Found::Refused, None) => count[3] += 1,
            (Found::Beside, None) => count[4] += 1,
            (Found::Same | Found::Beside, Some(_)) => {
                wrong("gives the expected values now, so its line in passes.tsv has to go".into())
            }
            (Found::Refused, Some(_)) => {
                wrong("is refused now, so its line in passes.tsv has to go".into())
            }
            (Found::Differs(what), _) => wrong(format!("other values, or none\n{what}")),
            (Found::Cannot(what), _) => wrong(format!("cannot run here\n{what}")),
        }
    }
    if is_whole {
        let gone = left.iter().map(|((path, index), target)| {
            format!("{path} {index} {target}: passes.tsv names it, but no such program runs")
        });
        lines.extend(gone);
    }
    let is_good = lines.is_empty();
    for (target, [same, differ, cannot, refused, other]) in counts {
        lines.push(format!(
            "{target}: {same} give the expected values; {differ} differ and {cannot} cannot run for a known reason; \
             {other} give what the run in place of the target gives, because no expected values are for this target; \
             {refused} are refused"
        ));
    }
    let beside: Vec<_> = runs
        .iter()
        .filter_map(|run| Some((run, run.beside.as_ref()?)))
        .collect();
    if !beside.is_empty() {
        let count = |wanted: fn(&Beside) -> bool| beside.iter().filter(|(_, b)| wanted(b)).count();
        lines.push(format!(
            "beside the run in place of the target: {} the same, {} other values, {} with nothing to compare",
            count(|b| *b == Beside::Same),
            count(|b| matches!(b, Beside::Differs(_))),
            count(|b| matches!(b, Beside::Nothing(_)))
        ));
        for (run, beside) in &beside {
            if let Beside::Differs(what) | Beside::Nothing(what) = beside {
                lines.push(format!(
                    "{} {} {}\n{what}",
                    run.key.0, run.key.1, run.target
                ));
            }
        }
    }
    (lines.join("\n") + "\n", is_good)
}

/// Says which targets have too few programs with the expected values.
pub fn enough(runs: &[Run]) -> Vec<String> {
    let count = |target: &Target| {
        let same = |run: &&Run| run.target == target.name && run.found == Found::Same;
        runs.iter().filter(same).count()
    };
    let few = TARGETS.iter().filter(|target| count(target) < target.least);
    few.map(|target| {
        let (name, count) = (target.name, count(target));
        format!(
            "only {count} programs give the expected values for {name}, so this says too little"
        )
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(found: Found) -> Run {
        Run {
            key: ("a.slang".into(), 1),
            target: "glsl",
            found,
            beside: None,
            commands: Vec::new(),
        }
    }

    fn is_good(ledger: &str, found: Found) -> bool {
        let reasons = [("why".to_string(), String::new())].into();
        let known = parse(ledger).unwrap();
        report(&[run(found)], &known, &reasons, true).1
    }

    #[test]
    fn values_without_expected_ones_are_compared_all_the_same() {
        let ended = |actual: &str| Outcome {
            actual: actual.into(),
            ..Outcome::new("interp", State::Pass, None)
        };
        assert_eq!(beside(&ended("1"), Some(&ended("1"))), Beside::Same);
        let differs = beside(&ended("1"), Some(&ended("2")));
        assert!(matches!(differs, Beside::Differs(_)));
        let stopped = Outcome {
            actual: "error".into(),
            ..Outcome::new("interp", State::Fail, None)
        };
        for passes in [ended("1"), stopped.clone()] {
            let nothing = beside(&passes, Some(&stopped));
            assert!(matches!(nothing, Beside::Nothing(_)));
        }
    }

    /// What is found for a program when the compiler ends like this.
    fn found_after(exit: Exit, said: &str, has_mono: bool) -> Option<Found> {
        let (stdout, stderr) = (Vec::new(), said.into());
        let compiler = Output {
            exit,
            stdout,
            stderr,
        };
        without_run(&compiler, has_mono)
    }

    #[test]
    fn a_program_that_the_compiler_refuses_is_counted() {
        let said =
            "error[E36107]: 'main' cannot run in the 'compute' stage for the target 'glsl'\n";
        for code in [2, 77] {
            let found = found_after(Exit::Code(code), said, false);
            assert_eq!(found, Some(Found::Refused));
            // Only the emitter has refused it, so the passes have something to run.
            assert_eq!(found_after(Exit::Code(code), said, true), None);
        }
        assert!(is_good("", Found::Refused));
    }

    #[test]
    fn a_mistake_of_the_compiler_fails_and_is_shown() {
        let broken = "error[S0002]: the passes made something that the target cannot express: x";
        for (exit, said) in [
            (Exit::Code(2), broken),
            (Exit::Code(77), broken),
            (Exit::Code(101), "thread 'main' panicked at x"),
            (Exit::Code(1), "x"),
            (Exit::Signal(11), ""),
            (Exit::Timeout, ""),
        ] {
            for has_mono in [false, true] {
                let found = found_after(exit, said, has_mono).unwrap();
                let (text, is_good) =
                    report(&[run(found)], &BTreeMap::new(), &BTreeMap::new(), true);
                assert!(!is_good, "{text}");
                assert!(text.starts_with("a.slang 1 glsl: "), "{text}");
                assert!(text.contains(said), "{text}");
            }
        }
    }

    #[test]
    fn a_difference_needs_a_reason() {
        let other = || Found::Differs("1 2".into());
        assert!(is_good("", Found::Same));
        assert!(!is_good("", other()));
        assert!(!is_good("", Found::Cannot("".into())));
        assert!(is_good("a.slang\t1\tglsl\tdiffers\twhy\n", other()));
        assert!(!is_good("a.slang\t1\tglsl\tdiffers\tother\n", other()));
        // A program that stops to run is not the known difference.
        assert!(!is_good(
            "a.slang\t1\tglsl\tdiffers\twhy\n",
            Found::Cannot("".into())
        ));
    }

    #[test]
    fn a_reason_goes_with_its_difference() {
        let line = "a.slang\t1\tglsl\tdiffers\twhy\n";
        assert!(!is_good(line, Found::Same));
        assert!(!is_good(line, Found::Refused));
        assert!(!is_good("b.slang\t0\tglsl\tcannot\twhy\n", Found::Same));
    }

    #[test]
    fn values_of_the_run_in_place_of_a_target_stand_for_missing_ones() {
        assert!(is_good("", Found::Beside));
        assert!(!is_good("a.slang\t1\tglsl\tdiffers\twhy\n", Found::Beside));
    }

    #[test]
    fn a_ledger_says_everything_once() {
        assert!(parse("a.slang\t1\tglsl\tdiffers\n").is_err());
        assert!(parse("a.slang\t1\tcuda\tdiffers\twhy\n").is_err());
        assert!(parse("a.slang\t1\tglsl\tmaybe\twhy\n").is_err());
        assert!(parse("a.slang\t1\tglsl+glsl\tdiffers\twhy\n").is_err());
        assert_eq!(
            parse("a.slang\t1\tglsl+wgsl\tcannot\twhy\n").unwrap().len(),
            2
        );
    }
}
