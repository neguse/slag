//! Runs compute tests on the GPU, with the MSL that the subject writes.
//!
//! `tools/metal-run.m` does the part that needs Metal, and it describes the plan that this module writes.

use std::fmt::Write;
use std::fs;
use std::path::Path;

use crate::bind::{self, Binder, Class, Machine, Memory, Target};
use crate::compute::{Known, Obstacle, Results, conformance_args, entry_args, undecided};
use crate::job::{self, Options, Pipeline};
use crate::json::Json;
use crate::judge;
use crate::ledger::{State, Verdict};
use crate::process::{self, Exit};
use crate::runner::{Lab, Outcome, read_json};
use crate::subject::Run;
use crate::test_input::{self, Data, Field, Input, Inputs, Texture, Value};
use crate::texture::Image;
use crate::work::{Test, digest};

const METHOD: &str = "gpu";
/// The exit code of the runner on a machine without a GPU for Metal.
const NO_DEVICE: i32 = 2;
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

impl Lab {
    pub fn run_on_gpu(&self, runner: &Path, test: &Test, source: &str) -> Result<Outcome, String> {
        let options = job::options(&test.directive, &test.path)?;
        let stages: &[_] = match options.pipeline {
            Pipeline::Compute => &[(options.entry.as_str(), "compute")],
            Pipeline::Draw => &[("vertexMain", "vertex"), ("fragmentMain", "fragment")],
            Pipeline::Mesh => &[("meshMain", "mesh"), ("fragmentMain", "fragment")],
            Pipeline::Other => return Ok(undecided(METHOD, "graphics-pipeline", String::new())),
        };
        let inputs = match test_input::parse(source) {
            Ok(inputs) => inputs,
            Err(error) => return Ok(undecided(METHOD, "bad-input", error)),
        };
        let mut outcome = self
            .run_metal(runner, test, source, &options, stages, inputs)
            .or_else(|obstacle| match obstacle {
                Obstacle::Input(error) => Ok(undecided(METHOD, "gpu-input", error)),
                Obstacle::Defect(error) => Err(error),
            })?;
        let has_failed = outcome.state().is_some_and(|state| state != State::Pass);
        let is_for_metal = test.directive.compute_targets().contains("metal")
            && options.missing_on_metal().is_none();
        if has_failed && !is_for_metal {
            // The expected text holds for other APIs, whose layouts and features differ from Metal's.
            outcome.verdict = Verdict::Decided(State::Undecided, Some("gpu-other-api".into()));
        }
        Ok(outcome)
    }

    fn run_metal(
        &self,
        runner: &Path,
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
        let mut commands = Vec::new();
        let mut functions = Vec::new();
        let mut reflection = Json::Null;
        let mut known = Known::default();
        let mut group = [1; 3];
        let mut stamp = 0;
        let mut last = None;
        let file = |stamp: u32, ending: &str| {
            let name = format!("{}-{}", test.path, test.directive.index);
            self.scratch_file(&format!("{name}-{stamp:08x}{ending}"))
        };
        for &(entry, stage) in stages {
            let mut args = entry_args(test, options, "metal", &inputs.entry_types, (entry, stage));
            args.extend(["-target", "metal"].map(str::to_string));
            known = self.known_types(Machine::Metal, test, &args, &inputs, &mut commands)?;
            args.extend(conformance_args(&known.conformances));
            stamp = digest(args.join("\n").as_bytes()) as u32;
            let (program, layout) = (file(stamp, ".metal"), file(stamp, ".metal.json"));
            args.extend(["-o", &program, "-reflection-json", &layout].map(str::to_string));
            let run = self.subject.slangc(args)?;
            commands.push(run.command.clone());
            if run.output.exit != Exit::Code(0) {
                let error = judge::harness_text(&run.output);
                return Ok(Outcome {
                    commands,
                    ..self.decide(METHOD, &run, Err(error))
                });
            }
            reflection = read_json(&layout)?;
            if stage != "fragment" {
                group = threads(&reflection);
            }
            let text = fs::read_to_string(&program)?;
            let name = function_name(&text, stage, entry)
                .ok_or(format!("{program} has no function for `{entry}`"))?;
            functions.push((program, name.to_string()));
            last = Some(run);
        }
        if options.pipeline != Pipeline::Compute {
            inputs.fields.extend(transform(&reflection));
        }
        // The global parameters have the same places in every stage, and here only the last stage has more of them.
        let binder = Binder::new(
            Machine::Metal,
            &reflection,
            &known.types,
            known.conformances,
        );
        let (memory, _) = binder.bind(&inputs).map_err(Obstacle::Input)?;
        let head = Head {
            pipeline: options.pipeline,
            functions: &functions,
            groups: options.dispatch,
            threads: group,
        };
        let text = print(&head, &memory).map_err(Obstacle::Input)?;
        let plan = file(stamp, ".plan");
        fs::write(&plan, text)?;
        let output = process::run(
            runner,
            std::slice::from_ref(&plan),
            &self.scratch,
            self.subject.limit,
        )?;
        commands.push(format!("{} {plan}", runner.display()));
        if output.exit == Exit::Code(NO_DEVICE) {
            return Ok(Outcome {
                verdict: Verdict::Skipped("tool-metal".into()),
                commands,
                ..Outcome::new(METHOD, State::Undecided, None)
            });
        }
        if output.exit != Exit::Code(0) {
            let error = judge::harness_text(&output);
            let command = String::new();
            return Ok(Outcome {
                commands,
                ..self.decide(METHOD, &Run { command, output }, Err(error))
            });
        }
        let compiled = last.ok_or("a pipeline without a stage".to_string())?.output;
        let results = Results {
            method: METHOD,
            buffers: read_buffers(&output.stdout_text(), &memory)?,
            console: process::Output {
                stdout: Vec::new(),
                ..compiled
            },
            commands,
        };
        Ok(self.judge_results(test, source, options, results)?)
    }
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

struct Head<'a> {
    pipeline: Pipeline,
    /// The file and the name of each function, in the order of the stages.
    functions: &'a [(String, String)],
    groups: [u32; 3],
    threads: [usize; 3],
}

impl Head<'_> {
    fn print(&self, text: &mut String) {
        for (index, (program, _)) in self.functions.iter().enumerate() {
            let _ = writeln!(text, "program p{index} {program}");
        }
        let functions = self.functions.iter().enumerate();
        let functions = functions.map(|(index, (_, name))| format!(" p{index} {name}"));
        let functions: String = functions.collect();
        let [x, y, z] = self.groups;
        let [tx, ty, tz] = self.threads;
        let _ = match self.pipeline {
            Pipeline::Draw => writeln!(text, "draw j{functions} 3 1 triangle"),
            Pipeline::Mesh => writeln!(text, "mesh j{functions} {x} {y} {z} {tx} {ty} {tz}"),
            _ => writeln!(text, "compute j{functions} {x} {y} {z} {tx} {ty} {tz}"),
        };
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
            let _ = writeln!(text, "set j v {VERTEX_BUFFER} vertices");
            let mut offset = 0;
            for (index, size) in ATTRIBUTES.iter().enumerate() {
                let stride = bytes.len() / 3;
                let _ = writeln!(
                    text,
                    "attribute j {index} float{size} {VERTEX_BUFFER} {offset} {stride}"
                );
                offset += size * 4;
            }
        }
    }
}

/// Writes the plan of one dispatch that shows the outputs in the end.
fn print(head: &Head, memory: &Memory) -> Result<String, String> {
    let mut plan = Printer::default();
    for (index, block) in memory.blocks.iter().enumerate() {
        let is_uniform = index <= bind::PARAMETERS;
        let spare = if is_uniform { SPARE } else { 0 };
        let size = block.len().next_multiple_of(4).max(4) + spare;
        let _ = writeln!(plan.text, "buffer b{index} {size} {}", hex(block));
    }
    for link in &memory.links {
        let name = plan.name(&link.target)?;
        let _ = writeln!(plan.text, "address b{} {} {name}", link.block, link.offset);
    }
    head.print(&mut plan.text);
    let stages: &[char] = match head.pipeline {
        Pipeline::Compute => &['c'],
        _ => &['v', 'f'],
    };
    for slot in &memory.slots {
        // The runner knows the class of a resource, so the number alone says where it goes.
        debug_assert_eq!(slot.class == Class::Sampler, is_sampler(&slot.target));
        let name = plan.name(&slot.target)?;
        for stage in stages {
            let _ = writeln!(plan.text, "set j {stage} {} {name}", slot.index);
        }
    }
    plan.text += "run j\n";
    for dump in &memory.dumps {
        let _ = writeln!(plan.text, "show b{}", dump.block);
    }
    Ok(plan.text)
}

fn is_sampler(target: &Target) -> bool {
    matches!(target, Target::Sampler(_))
}

/// Writes the lines that make the resources, each before its first use.
#[derive(Default)]
struct Printer {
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
                let _ = writeln!(self.text, "view {name} b{block} {}", metal_format(format)?);
            }
            Target::Texture(texture) => self.texture(&name, texture)?,
            Target::Sampler(sampler) => {
                let filter = if sampler.is_point { "point" } else { "linear" };
                let compare = if sampler.compares { "less" } else { "never" };
                let _ = writeln!(self.text, "sampler {name} {filter} repeat {compare}");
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
        let image = Image::new(texture)?;
        let format = metal_format(&texture.format)?;
        let shape = match image.dimension {
            _ if image.is_cube => "cube",
            1 => "1d",
            2 => "2d",
            _ => "3d",
        };
        // Metal has no smaller levels of a texture with one dimension, or of one with several samples.
        let is_single = image.dimension == 1 || texture.sample_count > 1;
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
        let usage = match texture.is_writable {
            true if format == "rg32uint" || format == "r32uint" || format == "r32sint" => {
                "read+write+atomic"
            }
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
}

/// Turns a name such as `RGBA32Float` into the one that the runner knows.
fn metal_format(name: &str) -> Result<String, String> {
    match name {
        "D32Float" => Ok("depth32float".into()),
        "D16Unorm" => Ok("depth16unorm".into()),
        // Metal reaches the 64 bits of a texel as two channels.
        "R64Uint" | "R64Sint" => Ok("rg32uint".into()),
        _ if name.starts_with("RGB3") => Err(format!("Metal has no format `{name}`")),
        _ => Ok(name.to_ascii_lowercase()),
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

/// Reads the lines of the runner that show the outputs.
fn read_buffers(stdout: &str, memory: &Memory) -> Result<Vec<job::Output>, String> {
    let lines = stdout.lines().zip(&memory.dumps);
    let buffers = lines.map(|(line, dump)| {
        let text = line.split_once(' ').map_or("", |(_, text)| text);
        let (pairs, _) = text.as_bytes().as_chunks::<2>();
        let byte = |pair: &[u8; 2]| {
            let pair = std::str::from_utf8(pair).ok()?;
            u8::from_str_radix(pair, 16).ok()
        };
        let bytes: Option<Vec<u8>> = pairs.iter().map(byte).collect();
        let bytes = bytes.ok_or(format!("the runner printed `{line}`"))?;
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

    fn plan(reflection: &str, lines: &str) -> String {
        let reflection = Json::parse(reflection).unwrap();
        let types = BTreeMap::new();
        let binder = Binder::new(Machine::Metal, &reflection, &types, Vec::new());
        let (memory, _) = binder.bind(&test_input::parse(lines).unwrap()).unwrap();
        let head = Head {
            pipeline: Pipeline::Compute,
            functions: &[("a.metal".into(), "main_0".into())],
            groups: [1; 3],
            threads: threads(&reflection),
        };
        print(&head, &memory).unwrap()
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
        let text = plan(&reflection, lines);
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
        assert!(plan(&reflection, line).contains("set j c 6 r1\n"));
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
        let functions = ["v", "f"].map(|name| (format!("{name}.metal"), name.to_string()));
        let head = Head {
            pipeline: Pipeline::Draw,
            functions: &functions,
            groups: [1; 3],
            threads: [1; 3],
        };
        let text = print(&head, &Memory::default()).unwrap();
        assert!(text.contains("draw j p0 v p1 f 3 1 triangle\n"), "{text}");
        assert!(text.contains("attribute j 2 float2 30 24 96\n"), "{text}");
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
