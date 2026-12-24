//! Runs compute tests on the GPU, with the MSL that the subject writes.
//!
//! `tools/metal-run.m` does the part that needs Metal, and it describes the plan that this module writes.

use std::fmt::Write;
use std::fs;
use std::path::Path;

use crate::bind::{self, Binder, Class, Machine, Memory, Target};
use crate::compute::{Obstacle, Results, conformance_args, kernel_args, undecided};
use crate::job::{self, Options};
use crate::json::Json;
use crate::judge;
use crate::ledger::{State, Verdict};
use crate::process::{self, Exit};
use crate::runner::{Lab, Outcome, read_json};
use crate::subject::Run;
use crate::test_input::{self, Inputs, Texture};
use crate::texture::Image;
use crate::work::{Test, digest};

const METHOD: &str = "gpu";
/// The exit code of the runner on a machine without a GPU for Metal.
const NO_DEVICE: i32 = 2;
/// Metal rounds the sizes of structures up, so a buffer gets more than the values of the test need.
const SPARE: usize = 256;

impl Lab {
    pub fn run_on_gpu(&self, runner: &Path, test: &Test, source: &str) -> Result<Outcome, String> {
        let options = job::options(&test.directive, &test.path)?;
        if options.is_graphics {
            return Ok(undecided(METHOD, "graphics-pipeline", String::new()));
        }
        let inputs = match test_input::parse(source) {
            Ok(inputs) => inputs,
            Err(error) => return Ok(undecided(METHOD, "bad-input", error)),
        };
        let mut outcome = self
            .run_metal(runner, test, source, &options, &inputs)
            .or_else(|obstacle| match obstacle {
                Obstacle::Input(error) => Ok(undecided(METHOD, "gpu-input", error)),
                Obstacle::Defect(error) => Err(error),
            })?;
        let has_failed = outcome.state().is_some_and(|state| state != State::Pass);
        if has_failed && !test.directive.compute_targets().contains("metal") {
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
        inputs: &Inputs,
    ) -> Result<Outcome, Obstacle> {
        if !inputs.global_types.is_empty() {
            let error = "the command line takes no arguments for global parameters";
            return Err(Obstacle::Input(error.into()));
        }
        let mut args = kernel_args(test, options, "metal", &inputs.entry_types);
        args.extend(["-target", "metal"].map(str::to_string));
        let mut commands = Vec::new();
        let known = self.known_types(Machine::Metal, test, &args, inputs, &mut commands)?;
        args.extend(conformance_args(&known.conformances));
        let stamp = digest(args.join("\n").as_bytes()) as u32;
        let file = |ending: &str| {
            let name = format!("{}-{}", test.path, test.directive.index);
            self.scratch_file(&format!("{name}-{stamp:08x}{ending}"))
        };
        let (program, layout, plan) = (file(".metal"), file(".metal.json"), file(".plan"));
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
        let reflection = read_json(&layout)?;
        let binder = Binder::new(
            Machine::Metal,
            &reflection,
            &known.types,
            known.conformances,
        );
        let (memory, _) = binder.bind(inputs).map_err(Obstacle::Input)?;
        let text = fs::read_to_string(&program)?;
        let kernel = kernel_name(&text, &options.entry)
            .ok_or(format!("{program} has no kernel `{}`", options.entry))?;
        let head = Head {
            program: &program,
            kernel,
            groups: options.dispatch,
            threads: threads(&reflection),
        };
        let text = print(&head, &memory).map_err(Obstacle::Input)?;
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
        let results = Results {
            method: METHOD,
            buffers: read_buffers(&output.stdout_text(), &memory)?,
            console: process::Output {
                stdout: Vec::new(),
                ..run.output
            },
            commands,
        };
        Ok(self.judge_results(test, source, options, results)?)
    }
}

/// Finds the name that the kernel has in the MSL. A name that means something in Metal, such as `main`, gets an ending.
fn kernel_name<'a>(text: &'a str, entry: &str) -> Option<&'a str> {
    let names = text.split("[[kernel]]").skip(1).filter_map(|rest| {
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
    program: &'a str,
    kernel: &'a str,
    groups: [u32; 3],
    threads: [usize; 3],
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
    let [x, y, z] = head.groups;
    let [tx, ty, tz] = head.threads;
    let (program, kernel) = (head.program, head.kernel);
    let _ = writeln!(
        plan.text,
        "program p {program}\ncompute j p {kernel} {x} {y} {z} {tx} {ty} {tz}"
    );
    for slot in &memory.slots {
        // The runner knows the class of a resource, so the number alone says where it goes.
        debug_assert_eq!(slot.class == Class::Sampler, is_sampler(&slot.target));
        let name = plan.name(&slot.target)?;
        let _ = writeln!(plan.text, "set j c {} {name}", slot.index);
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
            program: "a.metal",
            kernel: kernel_name("[[kernel]] void main_0(uint", "main").unwrap(),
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
        assert!(text.contains("compute j p main_0 1 1 1 4 1 1\n"), "{text}");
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
    fn finds_the_kernel() {
        let text = "[[kernel]] void a(\n[[kernel]] void main_0(";
        assert_eq!(kernel_name(text, "main"), Some("main_0"));
        assert_eq!(kernel_name(text, "a"), Some("a"));
        assert_eq!(kernel_name("", "a"), None);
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
