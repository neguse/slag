//! Judges the compute tests, which run a shader and look at its output buffers.
//!
//! Upstream compiles the shader into a CPU library that the host process runs.
//! `slagc` runs the shader itself from a job file.
//! The module `gpu` runs the MSL and the SPIR-V of either of them.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;

use crate::bind::{self, Binder, Machine};
use crate::gpu;
use crate::host::{self, Kernel};
use crate::job::{self, Options, Pipeline};
use crate::json::Json;
use crate::judge;
use crate::ledger::{State, Verdict};
use crate::process::{self, Exit, Output};
use crate::runner::{Lab, Outcome, methods, read_json, rules};
use crate::subject::{self, Side};
use crate::test_input::{self, Conformance, Inputs};
use crate::work::{Test, digest, golden};

/// Why a test has no verdict.
pub enum Obstacle {
    /// This program cannot hand the inputs to the kernel.
    Input(String),
    /// The runner or its surroundings are broken.
    Defect(String),
}

impl From<io::Error> for Obstacle {
    fn from(error: io::Error) -> Self {
        Obstacle::Defect(error.to_string())
    }
}

impl From<String> for Obstacle {
    fn from(error: String) -> Self {
        Obstacle::Defect(error)
    }
}

/// What a run leaves behind, in the same form for both subjects.
pub struct Results {
    pub method: &'static str,
    /// The text that the shader prints, and the diagnostics of the compiler.
    pub console: Output,
    pub buffers: Vec<job::Output>,
    pub commands: Vec<String>,
}

/// What the binder has to know about the values behind an interface.
#[derive(Default)]
pub struct Known {
    pub types: BTreeMap<String, Json>,
    pub conformances: Vec<Conformance>,
}

pub fn undecided(method: &'static str, reason: &str, detail: String) -> Outcome {
    Outcome {
        detail,
        ..Outcome::new(method, State::Undecided, Some(reason))
    }
}

impl Lab {
    pub fn compute(&self, test: &Test, source: &str) -> Result<Vec<Outcome>, String> {
        let methods = methods(test.kind, self.subject.side);
        let mut outcomes = Vec::new();
        if !gpu::METHODS.contains(&methods[0]) {
            let options = job::options(&test.directive, &test.path)?;
            outcomes.push(self.run_shader(test, source, &options, methods[0])?);
        }
        for method in gpu::METHODS {
            if let Some(runner) = self.runners.iter().find(|one| one.method == method) {
                outcomes.push(self.run_on_gpu(runner, test, source)?);
            } else if methods.contains(&method) {
                // The ledger keeps what a machine with a GPU has found out.
                outcomes.push(Outcome {
                    verdict: Verdict::Skipped("gpu-run".into()),
                    ..undecided(method, "gpu-run", String::new())
                });
            }
        }
        Ok(outcomes)
    }

    fn run_shader(
        &self,
        test: &Test,
        source: &str,
        options: &Options,
        method: &'static str,
    ) -> Result<Outcome, String> {
        if options.pipeline != Pipeline::Compute {
            return Ok(undecided(method, "graphics-pipeline", String::new()));
        }
        let inputs = match test_input::parse(source) {
            Ok(inputs) => inputs,
            Err(error) => return Ok(undecided(method, "bad-input", error)),
        };
        let mut outcome = match self.subject.side {
            Side::Upstream => self.run_kernel(test, source, options, &inputs),
            Side::Slag => {
                let target = run_as(&test.directive.compute_targets());
                self.interpret_kernel(test, source, options, &inputs, target)
            }
        }
        .or_else(|obstacle| match obstacle {
            Obstacle::Input(error) => Ok(undecided(method, "cpu-input", error)),
            Obstacle::Defect(error) => Err(error),
        })?;
        let has_failed = matches!(
            outcome.verdict,
            Verdict::Decided(State::Fail | State::BrokenOracle, _)
        );
        if self.subject.side == Side::Upstream
            && has_failed
            && let Some(feature) = options.missing_on_cpu()
        {
            outcome.verdict = Verdict::Decided(State::Undecided, Some("cpu-feature".into()));
            outcome.detail = format!("the CPU has no `{feature}`\n{}", outcome.detail);
        }
        Ok(outcome)
    }

    pub fn scratch_file(&self, name: &str) -> String {
        let file = self.scratch.join(name.replace('/', "-"));
        file.to_string_lossy().into_owned()
    }

    /// Compiles a kernel for the CPU with upstream and runs it in the host process.
    fn run_kernel(
        &self,
        test: &Test,
        source: &str,
        options: &Options,
        inputs: &Inputs,
    ) -> Result<Outcome, Obstacle> {
        let mut args = kernel_args(test, options, "cpu", &inputs.entry_types);
        args.extend(["-target", "shader-sharedlib"].map(str::to_string));
        let name = format!("{}-{}", test.path, test.directive.index);
        let mut commands = Vec::new();
        let known = self.known_types(Machine::Cpu, test, &args, inputs, &mut commands)?;
        args.extend(conformance_args(&known.conformances));
        // The name depends on the arguments, so that a stored answer never comes with the files of another command.
        let stamp = digest(args.join("\n").as_bytes()) as u32;
        let file = |ending: &str| self.scratch_file(&format!("{name}-{stamp:08x}{ending}"));
        let (library, layout, kernel) = (file(".dylib"), file(".json"), file(".kernel"));
        args.extend(["-o", &library, "-reflection-json", &layout].map(str::to_string));
        let mut run = self.subject.slangc(args)?;
        commands.push(run.command.clone());
        let method = methods(test.kind, self.subject.side)[0];
        if run.output.exit != Exit::Code(0) {
            let error = run.output.stderr_text();
            if !inputs.global_types.is_empty() {
                let error = format!("slangc takes no arguments for global parameters\n{error}");
                return Err(Obstacle::Input(error));
            }
            let judgement = Err(format!("the kernel does not compile\n{error}"));
            return Ok(Outcome {
                commands,
                ..self.decide(method, &run, judgement)
            });
        }
        let reflection = read_json(&layout)?;
        let binder = Binder::new(Machine::Cpu, &reflection, &known.types, known.conformances);
        let (memory, _) = binder.bind(inputs).map_err(Obstacle::Input)?;
        let scalars: Vec<_> = memory
            .dumps
            .iter()
            .map(|dump| dump.scalar.clone())
            .collect();
        let job = Kernel {
            library,
            entry: options.entry.clone(),
            dispatch: options.dispatch,
            memory,
        };
        fs::write(&kernel, job.print())?;
        let program = std::env::current_exe()?;
        let host = ["host".to_string(), kernel];
        let output = process::run(&program, &host, &self.scratch, self.subject.limit)?;
        commands.push(format!("{} {}", program.display(), host.join(" ")));
        let Some((printed, dumps)) = host::parse_dumps(&output.stdout_text()) else {
            let text = judge::harness_text(&output);
            run.output = output;
            return Ok(Outcome {
                commands,
                ..self.decide(method, &run, Err(format!("the kernel did not end\n{text}")))
            });
        };
        let buffers = dumps.into_iter().zip(scalars);
        let results = Results {
            method,
            console: Output {
                stdout: printed.into_bytes(),
                ..run.output
            },
            buffers: buffers
                .map(|(words, scalar)| job::Output { scalar, words })
                .collect(),
            commands,
        };
        Ok(self.judge_results(test, source, options, results)?)
    }

    /// Finds out what the values behind an interface need: the layout of their types, and the types that the kernel must know before it is built.
    pub fn known_types(
        &self,
        machine: Machine,
        test: &Test,
        args: &[String],
        inputs: &Inputs,
        commands: &mut Vec<String>,
    ) -> Result<Known, Obstacle> {
        let mut known = Known {
            conformances: inputs.conformances.clone(),
            ..Known::default()
        };
        let names = bind::object_types(inputs);
        if names.is_empty() {
            return Ok(known);
        }
        let name = format!("{}-{}", test.path, test.directive.index);
        let plan = self.scratch_file(&format!("{name}.{machine:?}.plan.json"));
        let more = ["-no-codegen", "-reflection-json", &plan].map(str::to_string);
        let run = self.subject.slangc([args, more.as_slice()].concat())?;
        commands.push(run.command);
        if fs::read_to_string(&plan).is_ok_and(|text| text.contains("\"Interface\"")) {
            known.types = self.layouts(test, args, &names, commands)?;
            let reflection = read_json(&plan)?;
            let binder = Binder::new(machine, &reflection, &known.types, known.conformances);
            known.conformances = binder.bind(inputs).map_err(Obstacle::Input)?.1;
        }
        Ok(known)
    }

    /// Asks the compiler for the layout of types that the kernel only sees behind an interface.
    fn layouts(
        &self,
        test: &Test,
        args: &[String],
        names: &[String],
        commands: &mut Vec<String>,
    ) -> Result<BTreeMap<String, Json>, Obstacle> {
        let is_container = |name: &&String| name.contains("Buffer<") || name.contains("Block<");
        let names: Vec<&String> = names.iter().filter(|name| !is_container(name)).collect();
        let base = test.path.rsplit('/').next().unwrap_or(&test.path);
        let mut text = format!("#include \"{base}\"\n");
        for (index, name) in names.iter().enumerate() {
            text += &format!("StructuredBuffer<{name}> slag_layout_{index};\n");
        }
        // The file lies next to the test, so that the imports of the test still work.
        let wrapper = format!("{}.layout.slang", test.path);
        fs::write(self.subject.root.join(&wrapper), text)?;
        let answer = self.scratch_file(&format!("{wrapper}.json"));
        let replace = |arg: &String| if *arg == test.path { &wrapper } else { arg }.clone();
        let mut args: Vec<String> = args.iter().map(replace).collect();
        args.extend(["-no-codegen", "-reflection-json", &answer].map(str::to_string));
        commands.push(self.subject.slangc(args)?.command);
        // Without the layouts, binding fails later with the name of the type.
        let reflection = read_json(&answer).unwrap_or(Json::Null);
        let parameters = reflection
            .get("parameters")
            .map(Json::list)
            .unwrap_or_default();
        let layout = |index: usize| {
            let wanted = format!("slag_layout_{index}");
            let is_wanted = |one: &&Json| one.get("name").and_then(Json::text) == Some(&wanted);
            parameters
                .iter()
                .find(is_wanted)?
                .get("type")?
                .get("resultType")
                .cloned()
        };
        let known = names.iter().enumerate();
        Ok(known
            .filter_map(|(index, name)| Some((name.to_string(), layout(index)?)))
            .collect())
    }

    /// Runs a shader in the interpreter of `slagc`, which stands for a target.
    pub fn interpret_kernel(
        &self,
        test: &Test,
        source: &str,
        options: &Options,
        inputs: &Inputs,
        target: &str,
    ) -> Result<Outcome, Obstacle> {
        let file = self.scratch_file(&format!("{}-{}.job", test.path, test.directive.index));
        fs::write(&file, job::print(options, inputs)?)?;
        let mut args = kernel_args(test, options, target, &[]);
        args.extend(["-run".to_string(), file]);
        // What the target refuses, the bytes of a buffer and the code that a function chooses depend on it.
        if let Some(format) = format_of(target) {
            args.extend(["-target".to_string(), format.to_string()]);
            // A target for which nothing is named has everything, but a capability alone would be all that it has.
            if let Some(profile) = &options.profile
                && options.compiler.iter().any(|arg| arg == "-capability")
            {
                args.extend(["-profile".to_string(), profile.clone()]);
            }
        }
        let run = self.subject.slangc(args)?;
        let judgement = match run.output.exit {
            Exit::Code(0) => job::parse_outputs(&run.output.stdout_text()),
            _ => Err(judge::harness_text(&run.output)),
        };
        match judgement {
            Err(error) => Ok(self.decide("interp", &run, Err(error))),
            Ok((printed, buffers)) => {
                let results = Results {
                    method: "interp",
                    console: Output {
                        stdout: printed.into_bytes(),
                        ..run.output
                    },
                    buffers,
                    commands: vec![run.command],
                };
                Ok(self.judge_results(test, source, options, results)?)
            }
        }
    }

    /// Compares the buffers and the printed text with the expectations of the test.
    pub fn judge_results(
        &self,
        test: &Test,
        source: &str,
        options: &Options,
        results: Results,
    ) -> Result<Outcome, String> {
        let directive = &test.directive;
        let read = |ending| golden(&self.subject.root, &test.path, directive.index, ending);
        let print = |buffer: &job::Output| {
            let scalar = buffer.scalar.as_deref().filter(|_| options.is_typed);
            judge::dump_words(scalar, &buffer.words)
        };
        let actual: String = results.buffers.iter().map(print).collect();
        let (expected, judgement) = match directive.option("filecheck-buffer") {
            Some(prefix) => (
                rules(source, prefix),
                judge::file_check(source, prefix, &actual),
            ),
            None => {
                let expected =
                    read(".expected.txt").ok_or("the file with the expected values is missing")?;
                let judgement = judge::typed_dump(&expected, &actual);
                (expected, judgement)
            }
        };
        let judgement = judgement.and_then(|()| match directive.option("filecheck") {
            Some(prefix) => {
                judge::file_check(source, prefix, &judge::harness_text(&results.console))
            }
            None => {
                // The compiler also warns about options that the harness never passes, so only the printed text counts.
                let printed = results.console.stdout_text();
                judge::golden("", &printed).map_err(|error| format!("printed text\n{error}"))
            }
        });
        let run = subject::Run {
            command: String::new(),
            output: results.console,
        };
        Ok(Outcome {
            expected,
            actual,
            commands: results.commands,
            ..self.decide(results.method, &run, judgement)
        })
    }
}

/// The target of a test for which the interpreter stands, which is the first one that it can stand for.
fn run_as(targets: &BTreeSet<&'static str>) -> &'static str {
    let is_near = |name: &&str| !matches!(*name, "cuda" | "llvm");
    let target = ["cpu", "vk"]
        .into_iter()
        .find(|name| targets.contains(name));
    target
        .or_else(|| targets.iter().copied().find(is_near))
        .unwrap_or("cpu")
}

/// Builds the part of the command line that both subjects share.
pub fn kernel_args(test: &Test, options: &Options, target: &str, types: &[String]) -> Vec<String> {
    let entry = (options.entry.as_str(), "compute");
    entry_args(test, options, target, types, entry)
}

/// Builds the part of the command line that both subjects share, for an entry point with its stage.
pub fn entry_args(
    test: &Test,
    options: &Options,
    target: &str,
    types: &[String],
    (entry, stage): (&str, &str),
) -> Vec<String> {
    let mut args = Vec::new();
    if !options
        .compiler
        .iter()
        .any(|arg| subject::is_optimization(arg))
    {
        args.push("-O0".to_string());
    }
    // The language applies to the files behind it only.
    if let Some(language) = &options.language {
        args.extend(["-lang".to_string(), language.clone()]);
    }
    args.push(test.path.clone());
    args.push(format!("-DTARGETS_{}", target.to_uppercase()));
    if !options.has_own_entries {
        let mut entry = entry.to_string();
        if !types.is_empty() {
            entry += &format!("<{}>", types.join(", "));
        }
        args.extend(["-entry", &entry, "-stage", stage].map(str::to_string));
    }
    args.extend(options.compiler.iter().cloned());
    args
}

/// The code that the harness runs for one of its targets on a device.
fn format_of(target: &str) -> Option<&'static str> {
    Some(match target {
        "vk" => "spirv",
        "glsl" => "glsl",
        "dx11" => "hlsl",
        "dx12" => "dxil",
        "metal" => "metal",
        "wgpu" => "wgsl",
        _ => return None,
    })
}

pub fn conformance_args(conformances: &[Conformance]) -> Vec<String> {
    let print = |one: &Conformance| {
        let id = one.id.map_or(String::new(), |id| format!("={id}"));
        [
            "-conformance".to_string(),
            format!("{}:{}{id}", one.derived, one.base),
        ]
    };
    conformances.iter().flat_map(print).collect()
}
