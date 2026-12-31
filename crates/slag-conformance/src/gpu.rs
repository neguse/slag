//! Runs compute tests on a GPU, with the MSL, the SPIR-V or the DXIL that the subject writes.
//!
//! `tools/metal-run.m` does the part that needs Metal, `tools/vulkan-run.c` the part that needs Vulkan, and `tools/d3d12-run.c` the part that needs Direct3D 12.
//! All of them describe the plan that this module writes for them.
//! `target-run`, an example of the crate `slag-passes`, takes the same plans without a GPU, for the module `passes`.

use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::bind::{self, Binder, Class, Machine, Memory, Place, Target};
use crate::compute::{Known, Obstacle, Results, conformance_args, entry_args, undecided};
use crate::job::{self, Options, Pipeline};
use crate::json::Json;
use crate::judge;
use crate::ledger::{State, Verdict};
use crate::process::{self, Exit, Output};
use crate::runner::{Lab, Outcome, read_json};
use crate::subject::Run;
use crate::test_input::{self, Data, Field, Input, Inputs, Texture, Value};
use crate::texture::Image;
use crate::work::{Test, digest};

/// The exit code of a runner that does not understand its plan.
const BAD_PLAN: i32 = 1;
/// The exit code of a runner when the device cannot do what the shader or a resource needs.
const LACKING: i32 = 4;
/// The size of the picture that upstream's harness draws.
const WINDOW: [usize; 2] = [1024, 768];
/// The last number that Metal has for a buffer, which no parameter of a test gets.
const VERTEX_BUFFER: usize = 30;
/// The number of floats in each attribute of a vertex.
const ATTRIBUTES: [usize; 7] = [3, 3, 2, 4, 4, 4, 4];
/// The triangle of upstream's harness: a position, a color, a place in a texture, and numbers.
#[rustfmt::skip]
const VERTICES: [f32; 72] = [
    0.0, 0.0, 0.5, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0,
    0.0, 1.0, 0.5, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0,
    1.0, 0.0, 0.5, 0.0, 1.0, 0.0, 1.0, 1.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0,
];
/// Metal rounds the sizes of structures up, so a buffer gets more than the values of the test need.
const SPARE: usize = 256;

/// How often vkd3d runs a test before wrong values count.
///
/// It gives shaders their buffers as textures, and when one thread writes to the same place twice, Metal keeps the first value now and then.
/// A mistake of slag whose values waver could hide behind this, so all other drivers run a test once.
const TRIES: usize = 5;

/// The ways to judge a test on a GPU, by their names in the ledger. Metal was the first one.
pub const METHODS: [&str; 6] = [METAL, VULKAN, LAVAPIPE, MOLTENVK, VKD3D, DIRECT3D];
const METAL: &str = "gpu";
const VULKAN: &str = "vulkan";
const LAVAPIPE: &str = "lavapipe";
const MOLTENVK: &str = "moltenvk";
const VKD3D: &str = "vkd3d";
const DIRECT3D: &str = "direct3d";

/// A program that runs plans, and what it runs them on.
pub struct Runner {
    pub method: &'static str,
    machine: Machine,
    program: PathBuf,
    /// What the program gets besides the plan.
    args: Vec<String>,
    /// Whether the plans run on the GPU of a virtual Mac, which gets some programs wrong that every real one gets right.
    is_virtual: bool,
    /// The program takes what the front half of the compiler gives to the passes, instead of code.
    /// Then these are the names of the target, as [`target`] gives them.
    passes_for: Option<(&'static str, &'static str)>,
}

impl Runner {
    /// Asks the program for the name of what it runs plans on, which tells the method.
    ///
    /// `device` is the library of a driver, or what the program calls an adapter. Without one the system or the program chooses.
    pub fn on(machine: Machine, program: PathBuf, device: Option<&Path>) -> Result<Runner, String> {
        let args: Vec<String> = device
            .iter()
            .map(|path| path.display().to_string())
            .collect();
        let ask = [vec!["--name".to_string()], args.clone()].concat();
        let limit = Duration::from_secs(60);
        let output = process::run(&program, &ask, Path::new("."), limit)
            .map_err(|error| format!("{}: {error}", program.display()))?;
        if output.exit != Exit::Code(0) {
            return Err(judge::harness_text(&output));
        }
        let name = output.stdout_text();
        Ok(Runner {
            method: method_of(machine, &name),
            machine,
            program,
            args,
            is_virtual: name.contains("Apple Paravirtual device"),
            passes_for: None,
        })
    }

    /// For the program that runs what the passes for a target leave. It needs no device, and binds as `machine` does.
    pub fn of_passes(
        program: PathBuf,
        machine: Machine,
        names: (&'static str, &'static str),
    ) -> Runner {
        Runner {
            method: "passes",
            machine,
            program,
            args: Vec::new(),
            is_virtual: false,
            passes_for: Some(names),
        }
    }
}

/// The method for a device with this name.
///
/// MoltenVK turns SPIR-V into MSL, and vkd3d turns DXIL into SPIR-V. Both can take valid code for something else.
/// Many programs rely on them, so what they make of a shader is a result of its own that no other driver can hide.
/// lavapipe can do much that the drivers without a GPU on other systems cannot, and its results must not stand for theirs.
fn method_of(machine: Machine, name: &str) -> &'static str {
    match machine {
        Machine::Metal => METAL,
        Machine::Direct3d if name.starts_with("vkd3d") => VKD3D,
        Machine::Direct3d => DIRECT3D,
        _ if name.starts_with("MoltenVK") => MOLTENVK,
        _ if name.starts_with("llvmpipe") => LAVAPIPE,
        _ => VULKAN,
    }
}

/// How the run of a plan ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    /// The program shows the buffers.
    Done,
    /// The shader, what is bound to it, the device or its compiler stopped the run.
    Failed,
    /// This machine cannot tell, for the reason with this name. Another one may.
    Missing(&'static str),
    /// The judge has written a wrong plan. The shader has no part in it, so no kind of test excuses it.
    BadPlan,
}

fn end(exit: Exit, machine: Machine) -> End {
    match (exit, machine) {
        (Exit::Code(0), _) => End::Done,
        (Exit::Code(BAD_PLAN), _) => End::BadPlan,
        (Exit::Code(LACKING), Machine::Metal) => End::Missing("metal-feature"),
        (Exit::Code(LACKING), Machine::Vulkan) => End::Missing("vulkan-feature"),
        (Exit::Code(LACKING), Machine::Direct3d) => End::Missing("direct3d-feature"),
        _ => End::Failed,
    }
}

/// How upstream's harness calls the target, and how the compilers do.
fn target(machine: Machine) -> (&'static str, &'static str) {
    match machine {
        Machine::Cpu => ("cpu", "shader-sharedlib"),
        Machine::Metal => ("metal", "metal"),
        Machine::Vulkan => ("vk", "spirv"),
        Machine::Direct3d => ("dx12", "dxil"),
    }
}

impl Lab {
    pub fn run_on_gpu(
        &self,
        runner: &Runner,
        test: &Test,
        source: &str,
    ) -> Result<Outcome, String> {
        let method = runner.method;
        if runner.is_virtual && self.not_on_virtual.contains(&test.path) {
            return Ok(Outcome {
                verdict: Verdict::Skipped("virtual-gpu".into()),
                ..Outcome::new(method, State::Undecided, None)
            });
        }
        let options = job::options(&test.directive, &test.path)?;
        let stages: &[_] = match options.pipeline {
            Pipeline::Compute => &[(options.entry.as_str(), "compute")],
            Pipeline::Draw => &[("vertexMain", "vertex"), ("fragmentMain", "fragment")],
            Pipeline::Mesh => &[("meshMain", "mesh"), ("fragmentMain", "fragment")],
            Pipeline::Task => &[
                ("taskMain", "amplification"),
                ("meshMain", "mesh"),
                ("fragmentMain", "fragment"),
            ],
            Pipeline::Other => return Ok(undecided(method, "graphics-pipeline", String::new())),
        };
        let inputs = match test_input::parse(source) {
            Ok(inputs) => inputs,
            Err(error) => return Ok(undecided(method, "bad-input", error)),
        };
        let missing = match runner.machine {
            Machine::Metal => options.missing_on_metal(),
            Machine::Direct3d => options.missing_on_direct3d(),
            // The runner asks the device itself for what the shader needs.
            Machine::Cpu | Machine::Vulkan => None,
        };
        // The expected text holds for the APIs that the test names. The layouts and features of others differ.
        let is_named = (test.directive.compute_targets()).contains(target(runner.machine).0);
        let counts = is_named && missing.is_none();
        let tries = if method == VKD3D && counts { TRIES } else { 1 };
        let name = format!("{} {}", test.path, test.directive.index);
        let mut outcome = until_right(tries, &name, || {
            self.run_stages(runner, test, source, &options, stages, inputs.clone())
                .or_else(|obstacle| match obstacle {
                    Obstacle::Input(error) => Ok(undecided(method, "gpu-input", error)),
                    Obstacle::Defect(error) => Err(error),
                })
        })?;
        let has_failed = outcome.state().is_some_and(|state| state != State::Pass);
        if has_failed && !counts {
            outcome.verdict = Verdict::Decided(State::Undecided, Some("gpu-other-api".into()));
        }
        Ok(outcome)
    }

    pub fn run_stages(
        &self,
        runner: &Runner,
        test: &Test,
        source: &str,
        options: &Options,
        stages: &[(&str, &str)],
        mut inputs: Inputs,
    ) -> Result<Outcome, Obstacle> {
        if !inputs.global_types.is_empty() {
            let error = "the command line takes no arguments for global parameters";
            return Err(Obstacle::Input(error.into()));
        }
        let (machine, method) = (runner.machine, runner.method);
        let (define, format) = runner.passes_for.unwrap_or(target(machine));
        let ending = match machine {
            Machine::Metal => ".metal",
            Machine::Direct3d => ".dxil",
            _ => ".spv",
        };
        let mut commands = Vec::new();
        let mut functions = Vec::new();
        let mut reflection = Json::Null;
        let mut known = Known::default();
        let mut stamp = 0;
        let mut last = None;
        let file = |stamp: u32, ending: &str| {
            let name = format!("{}-{}", test.path, test.directive.index);
            self.scratch_file(&format!("{name}-{stamp:08x}{ending}"))
        };
        for &(entry, stage) in stages {
            let mut args = entry_args(test, options, define, &inputs.entry_types, (entry, stage));
            args.extend(["-target", format].map(str::to_string));
            known = self.known_types(machine, test, &args, &inputs, &mut commands)?;
            args.extend(conformance_args(&known.conformances));
            stamp = digest(args.join("\n").as_bytes()) as u32;
            let (mut code, layout) = (file(stamp, ending), file(stamp, &format!("{ending}.json")));
            args.extend(["-o", &code, "-reflection-json", &layout].map(str::to_string));
            if runner.passes_for.is_some() {
                code = file(stamp, ".mono-ir");
                args.extend(["-mono-ir", &code].map(str::to_string));
            }
            let run = self.subject.slangc(args)?;
            commands.push(run.command.clone());
            if run.output.exit != Exit::Code(0) {
                let error = judge::harness_text(&run.output);
                if runner.passes_for.is_some() && refuses(&run.output) {
                    // Without code there is nothing to compare, and other methods judge whether that is right.
                    return Ok(Outcome {
                        commands,
                        ..undecided(method, REFUSED, error)
                    });
                }
                return Ok(Outcome {
                    commands,
                    ..self.decide(method, &run, Err(error))
                });
            }
            reflection = read_json(&layout)?;
            let name = if machine == Machine::Metal && runner.passes_for.is_none() {
                let text = fs::read_to_string(&code)?;
                function_name(&text, stage, entry)
                    .ok_or(format!("{code} has no function for `{entry}`"))?
                    .to_string()
            } else {
                String::new()
            };
            functions.push(Function {
                program: code,
                name,
                threads: threads(&reflection),
            });
            last = Some(run);
        }
        if options.pipeline != Pipeline::Compute {
            inputs.fields.extend(transform(&reflection));
        }
        // The global parameters have the same places in every stage, and here only the last stage has more of them.
        let binder = Binder::new(machine, &reflection, &known.types, known.conformances);
        let (memory, _) = binder.bind(&inputs).map_err(Obstacle::Input)?;
        let head = Head {
            machine,
            pipeline: options.pipeline,
            functions: &functions,
            groups: options.dispatch,
            shows_text: runner.passes_for.is_some(),
        };
        let text = print(&head, &memory).map_err(Obstacle::Input)?;
        let plan = file(stamp, &format!("{ending}.plan"));
        fs::write(&plan, text)?;
        let args = [vec![plan.clone()], runner.args.clone()].concat();
        let limit = self.subject.limit;
        let output = process::run_driver(&runner.program, &args, &self.scratch, limit)?;
        commands.push(format!("{} {}", runner.program.display(), args.join(" ")));
        match end(output.exit, machine) {
            End::Done => {}
            End::BadPlan => {
                let error = judge::harness_text(&output);
                return Err(Obstacle::Defect(format!("{plan}: {error}")));
            }
            End::Missing(reason) => {
                return Ok(Outcome {
                    verdict: Verdict::Skipped(reason.into()),
                    commands,
                    detail: judge::harness_text(&output),
                    ..Outcome::new(method, State::Undecided, None)
                });
            }
            End::Failed => {
                let error = judge::harness_text(&output);
                let command = String::new();
                return Ok(Outcome {
                    commands,
                    ..self.decide(method, &Run { command, output }, Err(error))
                });
            }
        }
        let compiled = last.ok_or("a pipeline without a stage".to_string())?.output;
        let shown = output.stdout_text();
        let (stdout, shown) = match head.shows_text {
            true => read_text(&shown)?,
            false => (Vec::new(), &*shown),
        };
        let results = Results {
            method,
            buffers: read_buffers(shown, &memory)?,
            console: Output { stdout, ..compiled },
            commands,
        };
        Ok(self.judge_results(test, source, options, results)?)
    }
}

/// Why there is no result of the passes when the compiler refuses the program.
pub const REFUSED: &str = "refused";

/// How `slagc` writes the number of a mistake of its own, such as a pass that breaks a rule of the target IR.
const OWN_MISTAKE: &str = "[S0002]";

/// Whether the compiler has ended with a diagnostic about the program: `REJECTED` and `UNSUPPORTED` of `slagc`.
///
/// Any other end is a mistake of the compiler, and a pass that goes wrong must not look like a target that lacks something.
/// When the compiler finds such a mistake itself, it ends with the code for a mistake in the program, so only the number tells them apart.
pub fn refuses(output: &Output) -> bool {
    matches!(output.exit, Exit::Code(2 | 77)) && !output.stderr_text().contains(OWN_MISTAKE)
}

/// Runs a test until its values are right, but no more than so many times.
///
/// One that fails without any values runs once. `tools/check.py` shows what this prints, as it does for a driver that crashes.
fn until_right(
    tries: usize,
    test: &str,
    mut run: impl FnMut() -> Result<Outcome, String>,
) -> Result<Outcome, String> {
    let is_wrong = |o: &Outcome| o.state() == Some(State::Fail) && !o.expected.is_empty();
    let mut outcome = run()?;
    let mut wrong = 0;
    while is_wrong(&outcome) && wrong + 1 < tries {
        wrong += 1;
        outcome = run()?;
    }
    if wrong > 0 && !is_wrong(&outcome) {
        let method = outcome.method;
        eprintln!(
            "attention: {method} gave wrong values {wrong} times, and then the right ones: {test}"
        );
    }
    Ok(outcome)
}

/// The matrix that upstream's harness gives to every test that draws, when the shader has a place for it.
fn transform(reflection: &Json) -> Option<Field> {
    let has = |json: &Json, name: &str| json.get("name").and_then(Json::text) == Some(name);
    let uniforms = reflection.get("parameters")?.list().iter();
    let uniforms = uniforms.clone().find(|one| has(one, "Uniforms"))?;
    let fields = uniforms.get("type")?.get("elementType")?.get("fields")?;
    fields
        .list()
        .iter()
        .find(|one| has(one, "modelViewProjection"))?;
    let one = |index: usize| if index.is_multiple_of(5) { 1f32 } else { 0.0 };
    let words = (0..16).map(|index| one(index).to_bits()).collect();
    let addresses = Vec::new();
    Some(Field {
        name: Some("Uniforms.modelViewProjection".into()),
        input: Input {
            value: Value::Data(Data { words, addresses }),
            is_output: false,
        },
    })
}

/// Finds the name that an entry point has in the MSL. A name that means something in Metal, such as `main`, gets an ending.
fn function_name<'a>(text: &'a str, stage: &str, entry: &str) -> Option<&'a str> {
    let mark = match stage {
        "compute" => "[[kernel]]",
        "vertex" => "[[vertex]]",
        "amplification" => "[[object]]",
        "mesh" => "[[mesh]]",
        _ => "[[fragment]]",
    };
    let names = text.split(mark).skip(1).filter_map(|rest| {
        let head = rest.split_once('(')?.0;
        head.split_whitespace().next_back()
    });
    let names: Vec<&str> = names.collect();
    let is_same = |name: &&&str| {
        let rest = name.strip_prefix(entry);
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('_'))
    };
    match names[..] {
        [only] => Some(only),
        _ => names.iter().find(is_same).copied(),
    }
}

/// Reads the number of threads in a group.
fn threads(reflection: &Json) -> [usize; 3] {
    let entry = reflection.get("entryPoints").map(Json::list);
    let size = entry
        .and_then(|entries| entries.first()?.get("threadGroupSize"))
        .map(Json::list)
        .unwrap_or_default();
    [0, 1, 2].map(|axis| size.get(axis).and_then(Json::number).unwrap_or(1))
}

/// One stage of a pipeline.
struct Function {
    /// The file with the code.
    program: String,
    /// The name in the MSL. SPIR-V and DXIL know the name themselves.
    name: String,
    /// How many threads a group has, which only Metal wants to know.
    threads: [usize; 3],
}

struct Head<'a> {
    machine: Machine,
    pipeline: Pipeline,
    /// In the order of the stages.
    functions: &'a [Function],
    groups: [u32; 3],
    /// The program runs without a device and shows what the shader prints. It finds the function and the size of its groups itself.
    shows_text: bool,
}

impl Head<'_> {
    fn print(&self, text: &mut String) {
        for (index, function) in self.functions.iter().enumerate() {
            let _ = writeln!(text, "program p{index} {}", function.program);
        }
        let is_metal = self.machine == Machine::Metal;
        let is_told = is_metal && !self.shows_text;
        let named = |index: usize| match is_told {
            true => format!(" p{index} {}", self.functions[index].name),
            false => format!(" p{index}"),
        };
        let threads = |index: usize| match self.functions[index].threads {
            [x, y, z] if is_told => format!(" {x} {y} {z}"),
            _ => String::new(),
        };
        let first = usize::from(self.pipeline == Pipeline::Task);
        let functions: String = (first..self.functions.len()).map(named).collect();
        let [x, y, z] = self.groups;
        let groups = format!(" {x} {y} {z}{}", threads(first));
        let _ = match self.pipeline {
            Pipeline::Draw => writeln!(text, "draw j{functions} 3 1 triangle"),
            Pipeline::Mesh | Pipeline::Task => writeln!(text, "mesh j{functions}{groups}"),
            _ => writeln!(text, "compute j{functions}{groups}"),
        };
        if self.pipeline == Pipeline::Task {
            let _ = writeln!(text, "amplify j{}{}", named(0), threads(0));
        }
        if self.pipeline == Pipeline::Compute {
            return;
        }
        let [w, h] = WINDOW;
        let _ = writeln!(text, "texture color 2d rgba8unorm {w} {h} 1 - 1 1 target");
        let _ = writeln!(text, "texture depth 2d depth32float {w} {h} 1 - 1 1 target");
        text.push_str("target j 0 color\ntarget j depth depth\n");
        if self.pipeline == Pipeline::Draw {
            let bytes: Vec<u8> = VERTICES.iter().flat_map(|x| x.to_le_bytes()).collect();
            let _ = writeln!(text, "buffer vertices {} {}", bytes.len(), hex(&bytes));
            let mut buffer = "vertices".to_string();
            if is_metal {
                let _ = writeln!(text, "set j v {VERTEX_BUFFER} vertices");
                buffer = VERTEX_BUFFER.to_string();
            }
            // Direct3D knows them by the semantic that upstream's harness gives to all of them.
            let semantic = match self.machine {
                Machine::Direct3d => "A",
                _ => "",
            };
            let mut offset = 0;
            for (index, size) in ATTRIBUTES.iter().enumerate() {
                let stride = bytes.len() / 3;
                let _ = writeln!(
                    text,
                    "attribute j {semantic}{index} float{size} {buffer} {offset} {stride}"
                );
                offset += size * 4;
            }
        }
    }
}

/// Writes the plan of one dispatch that shows the outputs in the end.
fn print(head: &Head, memory: &Memory) -> Result<String, String> {
    let mut plan = Printer {
        machine: head.machine,
        has_device: !head.shows_text,
        text: String::new(),
        count: 0,
    };
    for (index, block) in memory.blocks.iter().enumerate() {
        // The device limits the size of the push constants, and they have exactly the size that the reflection says.
        let is_uniform = index <= bind::PARAMETERS;
        let spare = if is_uniform && head.machine == Machine::Metal {
            SPARE
        } else {
            0
        };
        let size = block.len().next_multiple_of(4).max(4) + spare;
        let _ = writeln!(plan.text, "buffer b{index} {size} {}", hex(block));
    }
    for link in &memory.links {
        let name = plan.name(&link.target)?;
        let (block, offset) = (link.block, link.offset);
        let _ = match (head.machine, &link.target) {
            (Machine::Direct3d, Target::Block(_)) => {
                return Err("Direct3D has no addresses of buffers".into());
            }
            // There a handle is the number of a descriptor.
            (Machine::Direct3d, target) => {
                let class = class_of(target);
                writeln!(plan.text, "handle b{block} {offset} {class} {name}")
            }
            _ => writeln!(plan.text, "address b{block} {offset} {name}"),
        };
    }
    head.print(&mut plan.text);
    let stages: &[char] = match head.pipeline {
        Pipeline::Compute => &['c'],
        Pipeline::Task => &['a', 'v', 'f'],
        _ => &['v', 'f'],
    };
    for slot in &memory.slots {
        let name = plan.name(&slot.target)?;
        match slot.place {
            Place::Argument(class, index) => {
                // The runner knows the class of a resource, so the number alone says where it goes.
                debug_assert_eq!(class == Class::Sampler, is_sampler(&slot.target));
                for stage in stages {
                    let _ = writeln!(plan.text, "set j {stage} {index} {name}");
                }
            }
            Place::Descriptor {
                set,
                binding,
                element,
            } => {
                let _ = writeln!(plan.text, "set j {set} {binding} {element} {name}");
            }
            Place::Constants => {
                let _ = writeln!(plan.text, "push j {name}");
            }
            Place::Register {
                class,
                index,
                space,
            } => {
                let class = letter(class);
                let _ = writeln!(plan.text, "set j {class} {index} {space} {name}");
            }
        }
    }
    plan.text += "run j\n";
    if head.shows_text {
        plan.text += "text\n";
    }
    for dump in &memory.dumps {
        let _ = writeln!(plan.text, "show b{}", dump.block);
    }
    Ok(plan.text)
}

fn is_sampler(target: &Target) -> bool {
    matches!(target, Target::Sampler(_))
}

/// The letter of a class of registers.
fn letter(class: Class) -> char {
    match class {
        Class::Buffer => 'b',
        Class::Sampler => 's',
        Class::Unordered => 'u',
        _ => 't',
    }
}

/// The class of the descriptor that a handle stands for. With another one, what the shader reads is up to the driver.
fn class_of(target: &Target) -> char {
    match target {
        Target::Sampler(_) => 's',
        Target::Texture(texture) if !texture.is_writable => 't',
        Target::Elements { is_only_read, .. } if *is_only_read => 't',
        Target::Scene => 't',
        _ => 'u',
    }
}

/// Writes the lines that make the resources, each before its first use.
struct Printer {
    machine: Machine,
    /// Without a device, there is nothing that it or its runner cannot make.
    has_device: bool,
    text: String,
    count: usize,
}

impl Printer {
    /// Returns the name of what a pointer points at.
    fn name(&mut self, target: &Target) -> Result<String, String> {
        if let Target::Block(block) = target {
            return Ok(format!("b{block}"));
        }
        self.count += 1;
        let name = format!("r{}", self.count);
        match target {
            Target::Block(_) => {}
            Target::Texels(block, format) => {
                let format = self.format(format)?;
                let _ = writeln!(self.text, "view {name} b{block} {format}");
            }
            Target::Elements {
                block,
                stride,
                counter,
                ..
            } => {
                let counter = counter.map_or(String::new(), |block| format!(" b{block}"));
                let _ = writeln!(self.text, "elements {name} b{block} {stride}{counter}");
            }
            Target::Texture(texture) => self.texture(&name, texture)?,
            Target::Sampler(sampler) => {
                let filter = if sampler.is_point { "point" } else { "linear" };
                let compare = if sampler.compares { "less" } else { "never" };
                let _ = writeln!(self.text, "sampler {name} {filter} repeat {compare}");
            }
            Target::Scene if self.has_device && self.machine != Machine::Metal => {
                return Err("only the runner for Metal makes acceleration structures".into());
            }
            Target::Scene => {
                let corners = job::SCENE.as_flattened().iter();
                let bytes: Vec<u8> = corners.flat_map(|x| x.to_le_bytes()).collect();
                let _ = writeln!(self.text, "scene {name} {}", hex(&bytes));
            }
        }
        Ok(name)
    }

    fn texture(&mut self, name: &str, texture: &Texture) -> Result<(), String> {
        let is_metal = self.machine == Machine::Metal;
        let image = Image::new(texture)?;
        let format = self.format(&texture.format)?;
        let shape = match image.dimension {
            _ if image.is_cube => "cube",
            1 => "1d",
            2 => "2d",
            _ => "3d",
        };
        // Nothing has smaller levels of a texture with several samples, and Metal none of one with one dimension.
        let is_flat = image.dimension == 1 && is_metal && self.has_device;
        let is_single = is_flat || texture.sample_count > 1;
        let mips = if is_single { 1 } else { image.mips };
        let layers = match texture.array_length {
            0 => "-".to_string(),
            _ => image.layers.to_string(),
        };
        let size = [0, 1, 2].map(|axis| {
            if axis < image.dimension {
                image.size
            } else {
                1
            }
        });
        let is_whole = ["rg32uint", "r32uint", "r32sint"].contains(&format.as_str());
        let usage = match texture.is_writable {
            true if is_metal && is_whole => "read+write+atomic",
            true => "read+write",
            false => "read",
        };
        let samples = texture.sample_count.max(1);
        let [w, h, d] = size;
        let _ = writeln!(
            self.text,
            "texture {name} {shape} {format} {w} {h} {d} {layers} {mips} {samples} {usage}"
        );
        for layer in 0..image.layers {
            for mip in 0..mips {
                let texel = image.texel_size();
                let start = image.offset([0; 3], layer, mip).unwrap_or_default();
                let count = (image.size >> mip).max(1).pow(image.dimension as u32);
                let texels = &image.bytes[start..start + count * texel];
                let texels: Vec<u8> = texels
                    .chunks(texel)
                    .flat_map(|texel| texel.repeat(samples))
                    .collect();
                let _ = writeln!(self.text, "texels {name} {layer} {mip} {}", hex(&texels));
            }
        }
        Ok(())
    }

    /// Turns a name such as `RGBA32Float` into the one that the runner knows.
    fn format(&self, name: &str) -> Result<String, String> {
        let is_metal = self.machine == Machine::Metal;
        match name {
            "D32Float" => Ok("depth32float".into()),
            "D16Unorm" => Ok("depth16unorm".into()),
            // Metal reaches the 64 bits of a texel as two channels.
            "R64Uint" | "R64Sint" if is_metal => Ok("rg32uint".into()),
            _ if is_metal && name.starts_with("RGB3") => {
                Err(format!("Metal has no format `{name}`"))
            }
            _ => Ok(name.to_ascii_lowercase()),
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

/// Reads the bytes in a line of the runner, which has a name in front of them.
fn read_line(line: &str) -> Result<Vec<u8>, String> {
    let text = line.split_once(' ').map_or("", |(_, text)| text);
    let (pairs, _) = text.as_bytes().as_chunks::<2>();
    let byte = |pair: &[u8; 2]| {
        let pair = std::str::from_utf8(pair).ok()?;
        u8::from_str_radix(pair, 16).ok()
    };
    let bytes: Option<Vec<u8>> = pairs.iter().map(byte).collect();
    bytes.ok_or(format!("the runner printed `{line}`"))
}

/// Reads the line with what the shader prints. Gives the lines after it too.
pub fn read_text(stdout: &str) -> Result<(Vec<u8>, &str), String> {
    let (first, rest) = stdout.split_once('\n').unwrap_or((stdout, ""));
    match first.starts_with("text ") {
        true => Ok((read_line(first)?, rest)),
        false => Err(format!("the runner printed `{first}` instead of a text")),
    }
}

/// Reads the lines of the runner that show the outputs.
fn read_buffers(stdout: &str, memory: &Memory) -> Result<Vec<job::Output>, String> {
    let lines = stdout.lines().zip(&memory.dumps);
    let buffers = lines.map(|(line, dump)| {
        let bytes = read_line(line)?;
        let (words, _) = bytes[..dump.bytes.min(bytes.len())].as_chunks::<4>();
        Ok(job::Output {
            scalar: dump.scalar.clone(),
            words: words.iter().map(|word| u32::from_le_bytes(*word)).collect(),
        })
    });
    buffers.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn plan(machine: Machine, reflection: &str, lines: &str) -> String {
        let reflection = Json::parse(reflection).unwrap();
        let types = BTreeMap::new();
        let binder = Binder::new(machine, &reflection, &types, Vec::new());
        let (memory, _) = binder.bind(&test_input::parse(lines).unwrap()).unwrap();
        let head = Head {
            machine,
            pipeline: Pipeline::Compute,
            functions: &[function("a.metal", "main_0", threads(&reflection))],
            groups: [1; 3],
            shows_text: false,
        };
        print(&head, &memory).unwrap()
    }

    fn function(program: &str, name: &str, threads: [usize; 3]) -> Function {
        Function {
            program: program.into(),
            name: name.into(),
            threads,
        }
    }

    #[test]
    fn numbers_the_arguments_of_the_entry_point_after_the_global_ones() {
        let buffer = r#"{"kind": "resource", "baseShape": "structuredBuffer", "resultType": {"kind": "scalar", "scalarType": "int32"},
            "sizes": [{"kind": "constantBuffer", "value": 1}]}"#;
        let scalar = r#"{"kind": "scalar", "scalarType": "int32", "sizes": [{"kind": "uniform", "value": 4}]}"#;
        let reflection = format!(
            r#"{{"globalScope": {{"kind": "constantBuffer", "binding": {{"kind": "constantBuffer", "index": 0}}}},
            "parameters": [{{"name": "a", "binding": {{"kind": "constantBuffer", "index": 1}}, "type": {buffer}}}],
            "entryPoints": [{{"threadGroupSize": [4, 1, 1], "scope": {{"kind": "constantBuffer", "binding": {{"kind": "constantBuffer", "index": 0}}}},
            "parameters": [{{"name": "k", "binding": {{"kind": "uniform", "offset": 4}}, "type": {scalar}}},
                {{"name": "b", "binding": {{"kind": "constantBuffer", "index": 1}}, "type": {buffer}}}]}}]}}"#
        );
        let lines = "//TEST_INPUT:ubuffer(data=[1], stride=4):out,name=a\n//TEST_INPUT:set k = 7\n//TEST_INPUT:set b = ubuffer(data=[2], stride=4)";
        let text = plan(Machine::Metal, &reflection, lines);
        assert!(text.contains("buffer b1 264 0000000007000000\n"), "{text}");
        assert!(text.contains("compute j p0 main_0 1 1 1 4 1 1\n"), "{text}");
        for line in ["1 b2", "3 b3", "0 b0", "2 b1"] {
            assert!(text.contains(&format!("set j c {line}\n")), "{text}");
        }
        assert!(text.ends_with("run j\nshow b2\n"), "{text}");
    }

    #[test]
    fn the_elements_of_one_field_have_numbers_side_by_side() {
        let texture = r#"{"kind": "resource", "baseShape": "texture2D", "sizes": [{"kind": "shaderResource", "value": 1}]}"#;
        let reflection = format!(
            r#"{{"parameters": [{{"name": "a", "binding": {{"kind": "shaderResource", "index": 1}}, "type": {{"kind": "array", "elementCount": 3,
            "sizes": [{{"kind": "shaderResource", "value": 6}}], "elementType": {{"kind": "struct", "sizes": [{{"kind": "shaderResource", "value": 2}}], "fields": [
            {{"name": "t", "binding": {{"kind": "shaderResource", "index": 0}}, "type": {texture}}},
            {{"name": "u", "binding": {{"kind": "shaderResource", "index": 3}}, "type": {texture}}}]}}}}}}]}}"#
        );
        let line = "//TEST_INPUT:set a[2].u = Texture2D(size=1, content=one)";
        assert!(plan(Machine::Metal, &reflection, line).contains("set j c 6 r1\n"));
    }

    #[test]
    fn vulkan_gets_descriptors_and_push_constants() {
        let number = r#"{"kind": "scalar", "scalarType": "int32", "sizes": [{"kind": "uniform", "value": 4}]}"#;
        let buffer = r#"{"kind": "resource", "baseShape": "structuredBuffer", "resultType": {"kind": "scalar", "scalarType": "int32"},
            "sizes": [{"kind": "descriptorTableSlot", "value": 1}]}"#;
        let reflection = format!(
            r#"{{"parameters": [{{"name": "a", "binding": {{"kind": "descriptorTableSlot", "index": 3, "space": 1}}, "type": {buffer}}}],
            "entryPoints": [{{"threadGroupSize": [4, 1, 1], "scope": {{"kind": "constantBuffer", "binding": {{"kind": "pushConstantBuffer", "index": 0}}}},
            "parameters": [{{"name": "k", "binding": {{"kind": "uniform", "offset": 4}}, "type": {number}}}]}}]}}"#
        );
        let lines = "//TEST_INPUT:ubuffer(data=[1], stride=4):out,name=a\n//TEST_INPUT:set k = 7";
        let text = plan(Machine::Vulkan, &reflection, lines);
        for line in [
            // The device limits their size, so there is nothing to spare behind them.
            "buffer b1 8 0000000007000000",
            "program p0 a.metal",
            "compute j p0 1 1 1",
            "set j 1 3 0 b2",
            "push j b1",
        ] {
            assert!(text.contains(&format!("{line}\n")), "{text}");
        }
    }

    #[test]
    fn direct3d_gets_registers_and_the_size_of_the_elements() {
        let element = r#"{"kind": "struct", "sizes": [{"kind": "uniform", "value": 12}]}"#;
        let buffer = |kind: &str, access: &str| {
            format!(
                r#"{{"kind": "resource", "baseShape": "structuredBuffer", {access} "resultType": {element}, "sizes": [{{"kind": "{kind}", "value": 1}}]}}"#
            )
        };
        let read = buffer("shaderResource", "");
        let written = buffer("unorderedAccess", r#""access": "append","#);
        let block = format!(
            r#"{{"kind": "parameterBlock", "elementType": {{"kind": "struct", "fields": [
                {{"name": "k", "binding": {{"kind": "uniform", "offset": 0}}, "type": {{"kind": "scalar", "scalarType": "int32", "sizes": [{{"kind": "uniform", "value": 4}}]}}}},
                {{"name": "r", "binding": {{"kind": "shaderResource", "index": 0}}, "type": {read}}}], "sizes": [{{"kind": "uniform", "value": 16}}]}},
            "containerVarLayout": {{"binding": {{"kind": "constantBuffer", "index": 0}}}}, "sizes": [{{"kind": "subElementRegisterSpace", "value": 1}}]}}"#
        );
        let reflection = format!(
            r#"{{"parameters": [{{"name": "w", "binding": {{"kind": "unorderedAccess", "index": 2, "space": 1}}, "type": {written}}},
            {{"name": "p", "binding": {{"kind": "subElementRegisterSpace", "index": 3}}, "type": {block}}}]}}"#
        );
        let lines = "//TEST_INPUT:ubuffer(data=[1 2 3], stride=12):out,name=w\n//TEST_INPUT:set p.k = 7\n//TEST_INPUT:set p.r = ubuffer(data=[4 5 6], stride=12)";
        let text = plan(Machine::Direct3d, &reflection, lines);
        for line in [
            "elements r1 b2 12 b3",
            "set j u 2 1 r1",
            "buffer b4 16 07000000000000000000000000000000",
            "set j b 0 3 b4",
            "elements r2 b5 12",
            "set j t 0 3 r2",
        ] {
            assert!(text.contains(&format!("{line}\n")), "{line}\n{text}");
        }
        // Before shader model 5.1 there is one space, and the numbers of the block come after the others.
        let binding = r#""binding": {"kind": "subElementRegisterSpace", "index": 3}"#;
        let bindings = r#""bindings": [{"kind": "constantBuffer", "index": 1}, {"kind": "shaderResource", "index": 4}]"#;
        let own = r#""sizes": [{"kind": "subElementRegisterSpace", "value": 1}]"#;
        let both = r#""sizes": [{"kind": "constantBuffer", "value": 1}, {"kind": "shaderResource", "value": 1}]"#;
        let old = reflection.replace(binding, bindings).replace(own, both);
        let text = plan(Machine::Direct3d, &old, lines);
        for line in ["set j b 1 0 b4", "set j t 4 0 r2"] {
            assert!(text.contains(&format!("{line}\n")), "{line}\n{text}");
        }
    }

    #[test]
    fn all_samples_of_a_texel_are_the_same() {
        let texture = r#"{"kind": "resource", "baseShape": "texture2D", "multisample": true, "sizes": [{"kind": "descriptorTableSlot", "value": 1}]}"#;
        let reflection = format!(
            r#"{{"parameters": [{{"name": "t", "binding": {{"kind": "descriptorTableSlot", "index": 0}}, "type": {texture}}}]}}"#
        );
        let line =
            "//TEST_INPUT:Texture2D(size=1, content=one, format=R32Float, sampleCount=four):name=t";
        let text = plan(Machine::Vulkan, &reflection, line);
        let made = "texture r1 2d r32float 1 1 1 - 1 4 read\n";
        let filled = format!("texels r1 0 0 {}\n", "0000803f".repeat(4));
        assert!(text.contains(&(made.to_string() + &filled)), "{text}");
    }

    #[test]
    fn what_a_translator_makes_of_a_shader_is_a_result_of_its_own() {
        for (machine, name, method) in [
            (Machine::Vulkan, "MoltenVK 1.4.2 on Apple M4", "moltenvk"),
            (Machine::Vulkan, "SwiftShader driver", "vulkan"),
            (
                Machine::Direct3d,
                "vkd3d with MoltenVK on Apple M4",
                "vkd3d",
            ),
            (
                Machine::Vulkan,
                "llvmpipe Mesa 25.2.8 on llvmpipe",
                "lavapipe",
            ),
            (
                Machine::Direct3d,
                "Microsoft Basic Render Driver",
                "direct3d",
            ),
        ] {
            assert_eq!(method_of(machine, name), method);
        }
    }

    #[test]
    fn wrong_values_count_after_the_last_try() {
        use State::{Fail, Pass};
        let play = |tries: usize, states: &[State], expected: &str| {
            let mut runs = 0;
            let outcome = until_right(tries, "a.slang", || {
                runs += 1;
                Ok(Outcome {
                    expected: expected.into(),
                    ..Outcome::new(VKD3D, states[runs - 1], None)
                })
            });
            (outcome.unwrap().state(), runs)
        };
        assert_eq!(play(3, &[Fail, Fail, Pass], "1"), (Some(Pass), 3));
        assert_eq!(play(3, &[Fail, Fail, Fail, Pass], "1"), (Some(Fail), 3));
        assert_eq!(play(1, &[Fail, Pass], "1"), (Some(Fail), 1));
        // This one did not run to its end, so there are no values.
        assert_eq!(play(3, &[Fail, Pass], ""), (Some(Fail), 1));
    }

    #[test]
    fn a_wrong_plan_never_looks_like_a_result() {
        for machine in [Machine::Metal, Machine::Vulkan, Machine::Direct3d] {
            assert_eq!(end(Exit::Code(0), machine), End::Done);
            assert_eq!(end(Exit::Code(1), machine), End::BadPlan);
            assert_eq!(end(Exit::Code(3), machine), End::Failed);
            assert_eq!(end(Exit::Signal(11), machine), End::Failed);
        }
        for (machine, reason) in [
            (Machine::Metal, "metal-feature"),
            (Machine::Vulkan, "vulkan-feature"),
            (Machine::Direct3d, "direct3d-feature"),
        ] {
            assert_eq!(end(Exit::Code(4), machine), End::Missing(reason));
        }
        // Without a device there is no runner in the first place.
        assert_eq!(end(Exit::Code(2), Machine::Vulkan), End::Failed);
    }

    #[test]
    fn finds_the_functions() {
        let text = "[[kernel]] void a(\n[[kernel]] void main_0(\n[[vertex]] V vertexMain(";
        assert_eq!(function_name(text, "compute", "main"), Some("main_0"));
        assert_eq!(function_name(text, "compute", "a"), Some("a"));
        assert_eq!(function_name(text, "vertex", "b"), Some("vertexMain"));
        assert_eq!(function_name("", "compute", "a"), None);
    }

    #[test]
    fn a_test_that_draws_gets_the_triangle_and_the_matrix() {
        let reflection = r#"{"parameters": [{"name": "Uniforms", "binding": {"kind": "constantBuffer", "index": 0}, "type": {"kind": "constantBuffer",
            "elementType": {"kind": "struct", "fields": [{"name": "modelViewProjection", "type": {}}]}}}]}"#;
        let matrix = transform(&Json::parse(reflection).unwrap()).unwrap();
        assert_eq!(matrix.name.unwrap(), "Uniforms.modelViewProjection");
        assert_eq!(transform(&Json::parse("{}").unwrap()), None);
        let functions = ["v", "f"].map(|name| function(&format!("{name}.metal"), name, [1; 3]));
        let head = Head {
            machine: Machine::Metal,
            pipeline: Pipeline::Draw,
            functions: &functions,
            groups: [1; 3],
            shows_text: false,
        };
        let text = print(&head, &Memory::default()).unwrap();
        assert!(text.contains("draw j p0 v p1 f 3 1 triangle\n"), "{text}");
        assert!(text.contains("attribute j 2 float2 30 24 96\n"), "{text}");
        let head = Head {
            machine: Machine::Vulkan,
            ..head
        };
        let text = print(&head, &Memory::default()).unwrap();
        assert!(text.contains("draw j p0 p1 3 1 triangle\n"), "{text}");
        assert!(
            text.contains("attribute j 2 float2 vertices 24 96\n"),
            "{text}"
        );
    }

    #[test]
    fn an_amplification_shader_starts_the_meshes() {
        let functions = [("a", [2, 1, 1]), ("m", [4, 3, 1]), ("f", [1; 3])]
            .map(|(name, threads)| function(&format!("{name}.metal"), name, threads));
        let mut memory = Memory::default();
        memory.slots.push(bind::Slot {
            place: Place::Argument(Class::Buffer, 1),
            target: Target::Block(2),
        });
        let head = Head {
            machine: Machine::Metal,
            pipeline: Pipeline::Task,
            functions: &functions,
            groups: [5, 6, 7],
            shows_text: false,
        };
        let text = print(&head, &memory).unwrap();
        assert!(text.contains("mesh j p1 m p2 f 5 6 7 4 3 1\n"), "{text}");
        assert!(text.contains("amplify j p0 a 2 1 1\n"), "{text}");
        for stage in ["a", "v", "f"] {
            assert!(text.contains(&format!("set j {stage} 1 b2\n")), "{text}");
        }
        let head = Head {
            machine: Machine::Direct3d,
            ..head
        };
        let text = print(&head, &Memory::default()).unwrap();
        assert!(
            text.contains("mesh j p1 p2 5 6 7\namplify j p0\n"),
            "{text}"
        );
    }

    #[test]
    fn reads_what_the_runner_shows() {
        let memory = Memory {
            dumps: vec![bind::Dump {
                block: bind::GLOBALS,
                bytes: 4,
                scalar: None,
            }],
            ..Memory::default()
        };
        let buffers = read_buffers("b0 0100000002000000\n", &memory).unwrap();
        assert_eq!(buffers[0].words, [1]);
        assert!(read_buffers("b0 zz\n", &memory).is_err());
    }
}
