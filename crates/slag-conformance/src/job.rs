//! Compute tests: the options of upstream's `render-test`, and the job file that tells `slagc` what to run.
//!
//! # The job file
//!
//! `slagc <file> -entry <name> -stage compute <options> -run <job>` compiles the shader, runs it in the interpreter, and prints the output buffers.
//! The options are those of `slangc`, among them `-lang <language>` before the file, `-DTARGETS_CPU` or the like, and `-matrix-layout-row-major`.
//! `<job>` is a text file with one item on each line, and single spaces between the words of an item.
//!
//! ```text
//! slag-job 1
//! entry <function>
//! dispatch <groups x> <groups y> <groups z>
//! global-type <type>
//! entry-type <type>
//! conformance <type> <interface> <id or ->
//! buffer <path> <stride> <count> <counter or -> <format or -> <in or out> <words...>
//! address <path> <word> <path of a buffer>
//! data <path> <words...>
//! object <path> <type or ->
//! specialize <path> <types...>
//! texture <path> <1d, 2d, 3d, or cube> <read or write> <layers or -> <size> <mips> <samples> <format> <plain or depth>
//! texels <path> <layer> <mip> <words...>
//! sampler <path> <linear or point> <plain or compare>
//! acceleration-structure <path> <words...>
//! ```
//!
//! - `entry` names the function that runs. A line with it has to be there, and an `-entry` on the command line has to name the same one.
//! - Types have no spaces inside, as in `Material<1,2>`.
//! - Numbers are decimal, and `words` are 32-bit words in hexadecimal without a prefix. The words of a buffer or of data are its memory in little-endian order. The words of a buffer give all of it.
//! - `<count>` is the number of elements in a buffer, and `<stride>` is the size of one in bytes. A stride of 0 means a buffer without a structure, which counts words.
//! - A path starts at a global parameter or at a parameter of the entry point, as in `a.b[1].c`. A step `#2` is the third field or element of its parent, and `#2` at the start is the third parameter that is not a varying one, with the global parameters first. A path goes through a constant buffer or a parameter block without a step of its own.
//! - `conformance` makes a type available for dynamic dispatch through an interface, and the number is its id if the test asks for one.
//! - `<counter>` is the first value of the counter that belongs to the buffer.
//! - `global-type` and `entry-type` give the arguments for generic parameters and for parameters behind an interface, in order. `__Dynamic` asks for dynamic dispatch.
//! - `object` says that the value at the path is created with this type. It comes before the items for its content, whose paths go on from the same path. It appears for constant buffers and parameter blocks, for values behind an interface, and for buffers whose elements are listed one by one.
//! - `specialize` gives the type arguments for the value at the path, which its other items describe.
//! - `address` puts the 64-bit address of an earlier buffer into two words of the buffer at the path, starting at `<word>`.
//! - The layers of a cube texture count its faces, and `-` means that the texture is not an array. `texels` gives every channel of every texel of one mip level, in the order channel, x, y, z. A channel is the bits of a 32-bit float for the `Unorm` and `Float` formats, an integer for the `Sint` and `Uint` formats, and two words with the low one first for formats with 64 bits. All samples of a pixel get the same.
//! - Plain data that no item mentions is zero, as in upstream's harness. Resources that no item mentions stay unbound.
//! - `acceleration-structure` gives the corners of triangles, which are opaque and have two sides. One instance shows them where they are.
//!
//! The standard output holds the text that the shader prints, which ends with a line break when it is not empty, and then one line for each `out` buffer, in the order of the job file:
//!
//! ```text
//! output <path> <element type or -> <words...>
//! ```
//!
//! The element type is the scalar type of one element: `bool`, `int8_t`, `uint8_t`, `int16_t`, `uint16_t`, `int32_t`, `uint32_t`, `int64_t`, `uint64_t`, `intptr_t`, `uintptr_t`, `half`, `float`, or `double`. For a vector or a matrix it is the type of its parts, and `-` stands for everything else.
//! The exit code is 0 after a normal end, and 77 with a diagnostic when `slagc` does not support something yet.

use std::fmt::Write;

use crate::directive::Directive;
use crate::test_input::{Input, Inputs, Texture, Value};
use crate::texture::Image;

/// What runs the shaders of a test.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pipeline {
    Compute,
    /// One triangle, whose fragments write to the buffers.
    Draw,
    /// Groups of a mesh shader, whose fragments write to the buffers.
    Mesh,
    /// Groups of an amplification shader, which start those of a mesh shader.
    Task,
    /// Ray tracing, an amplification shader, or a test that compares pictures.
    Other,
}

/// The options of a compute test that matter without a GPU.
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    /// Prints values with their type instead of plain words.
    pub is_typed: bool,
    pub entry: String,
    /// The entry points come from the attributes in the source.
    pub has_own_entries: bool,
    pub dispatch: [u32; 3],
    /// Arguments for the compiler.
    pub compiler: Vec<String>,
    /// The profile that the device is asked for. It says what code for the target can use.
    pub profile: Option<String>,
    /// The language of the source, when the name of the file does not tell it.
    pub language: Option<String>,
    pub pipeline: Pipeline,
    /// Features that the device must have.
    pub features: Vec<String>,
}

/// The features that upstream's CPU device has.
const ON_CPU: [&str; 5] = [
    "software-device",
    "parameter-block",
    "timestamp-query",
    "timestamp-calibration",
    "pointer",
];
/// The features that upstream's Metal device can have. It names no types, although Metal has some of them.
const ON_METAL: [&str; 10] = [
    "hardware-device",
    "surface",
    "rasterization",
    "resource-heaps",
    "resource-aliasing",
    "acceleration-structure",
    "ray-query",
    "argument-buffer-tier-2",
    "parameter-block",
    "residency-set",
];
/// The features that upstream's Direct3D 12 device can have, as far as its tests ask for them.
const ON_DIRECT3D: [&str; 15] = [
    "hardware-device",
    "software-device",
    "parameter-block",
    "bindless",
    "ray-query",
    "realtime-clock",
    "mesh-shader",
    "wave-ops",
    "cooperative-vector",
    "half",
    "double",
    "int16",
    "int64",
    "atomic-float",
    "atomic-int64",
];

impl Options {
    /// Names a feature that upstream's CPU device does not have, for which the upstream harness skips the line.
    pub fn missing_on_cpu(&self) -> Option<&str> {
        self.missing(&ON_CPU)
    }

    /// Names a feature that upstream's Metal device does not have, for which the upstream harness skips the line.
    pub fn missing_on_metal(&self) -> Option<&str> {
        self.missing(&ON_METAL)
    }

    /// Names a feature that upstream's Direct3D 12 device does not have, for which the upstream harness skips the line.
    pub fn missing_on_direct3d(&self) -> Option<&str> {
        self.missing(&ON_DIRECT3D)
    }

    fn missing(&self, present: &[&str]) -> Option<&str> {
        let is_missing = |name: &&String| !present.contains(&name.as_str());
        self.features.iter().find(is_missing).map(String::as_str)
    }
}

/// Reads the arguments of a compute test. Options that only choose a GPU feature are left out.
pub fn options(directive: &Directive, path: &str) -> Result<Options, String> {
    let mut options = Options {
        is_typed: false,
        entry: "computeMain".into(),
        has_own_entries: false,
        dispatch: [1; 3],
        compiler: Vec::new(),
        profile: None,
        language: None,
        pipeline: match directive.command.as_str() {
            _ if directive.has_arg("-compute") => Pipeline::Compute,
            "COMPARE_COMPUTE" => Pipeline::Compute,
            "COMPARE_RENDER_COMPUTE" => Pipeline::Draw,
            _ => Pipeline::Other,
        },
        features: Vec::new(),
    };
    let mut language = (!path.ends_with(".slang")).then(|| "slang".to_string());
    let mut args = directive.args.iter();
    while let Some(arg) = args.next() {
        let mut value = || args.next().cloned().ok_or(format!("`{arg}` needs a value"));
        match arg.as_str() {
            "-output-using-type" => options.is_typed = true,
            "-entry" => options.entry = value()?,
            "-no-default-entry-point" => options.has_own_entries = true,
            "-source-language" => language = Some(value()?),
            "-allow-glsl" => options.compiler.push(arg.clone()),
            "-gcompute" => options.pipeline = Pipeline::Draw,
            "-mesh" => options.pipeline = Pipeline::Mesh,
            "-task" => options.pipeline = Pipeline::Task,
            "-graphics" | "-rt" => options.pipeline = Pipeline::Other,
            "-xslang" | "-Xslang" | "-compile-arg" => options.compiler.push(value()?),
            "-Xslang..." => {
                let inner = args.by_ref().take_while(|inner| *inner != "-X.").cloned();
                options.compiler.extend(inner);
            }
            "-compute-dispatch" => {
                let text = value()?;
                let sizes: Result<Vec<u32>, _> = text.split(',').map(str::parse).collect();
                options.dispatch = sizes
                    .ok()
                    .and_then(|sizes| sizes.try_into().ok())
                    .ok_or(format!("bad dispatch size `{text}`"))?;
            }
            "-render-features" | "-render-feature" => {
                options
                    .features
                    .extend(value()?.split(',').map(str::to_string));
            }
            "-profile" => options.profile = Some(value()?),
            "-capability" | "-capabilities" | "-nvapi-slot" => drop(value()?),
            // Arguments for a downstream compiler such as DXC.
            _ if arg.starts_with("-X") && arg.ends_with("...") => {
                args.by_ref()
                    .take_while(|inner| *inner != "-X.")
                    .for_each(drop);
            }
            _ if arg.starts_with("-X") => drop(value()?),
            _ if arg.starts_with('-') => {}
            _ => return Err(format!("unexpected argument `{arg}`")),
        }
    }
    let has_layout = |arg: &String| arg.starts_with("-matrix-layout-");
    if !options.compiler.iter().any(has_layout) {
        // `render-test` uses the default of the API, which differs from the default of `slangc`.
        options.compiler.push("-matrix-layout-row-major".into());
    }
    options.language = language;
    Ok(options)
}

/// Writes the job file for the inputs of a test.
pub fn print(options: &Options, inputs: &Inputs) -> Result<String, String> {
    let [x, y, z] = options.dispatch;
    let mut text = format!(
        "slag-job 1\nentry {}\ndispatch {x} {y} {z}\n",
        options.entry
    );
    for name in &inputs.global_types {
        let _ = writeln!(text, "global-type {}", compact(name));
    }
    for name in &inputs.entry_types {
        let _ = writeln!(text, "entry-type {}", compact(name));
    }
    for one in &inputs.conformances {
        let id = one.id.map_or("-".to_string(), |id| id.to_string());
        let _ = writeln!(
            text,
            "conformance {} {} {id}",
            compact(&one.derived),
            compact(&one.base)
        );
    }
    for (index, field) in inputs.fields.iter().enumerate() {
        let path = field.name.clone().unwrap_or(format!("#{index}"));
        print_input(&mut text, &path, &field.input)?;
    }
    Ok(text)
}

/// The triangle that `render-test` puts into every acceleration structure.
pub const SCENE: [[f32; 3]; 3] = [[0.0, 0.0, 0.5], [0.0, 1.0, 0.5], [1.0, 0.0, 0.5]];

fn print_input(text: &mut String, path: &str, input: &Input) -> Result<(), String> {
    let direction = if input.is_output { "out" } else { "in" };
    match &input.value {
        Value::Data(data) => {
            let _ = writeln!(text, "data {path}{}", print_words(&data.words));
        }
        Value::Buffer(buffer) => {
            let counter = buffer
                .counter
                .map_or("-".to_string(), |counter| counter.to_string());
            let format = buffer.format.as_deref().unwrap_or("-");
            let stride = buffer.stride;
            let words = buffer.words();
            let count = words.len() * 4 / if stride == 0 { 4 } else { stride };
            let words = print_words(&words);
            let _ = writeln!(
                text,
                "buffer {path} {stride} {count} {counter} {format} {direction}{words}"
            );
            for (word, target) in &buffer.data.addresses {
                let _ = writeln!(text, "address {path} {word} {target}");
            }
        }
        Value::Texture(texture) => print_texture(text, path, texture)?,
        Value::TextureSampler(texture, sampler) => {
            print_texture(text, path, texture)?;
            print_sampler(text, path, sampler.is_point, sampler.compares);
        }
        Value::Sampler(sampler) => print_sampler(text, path, sampler.is_point, sampler.compares),
        Value::AccelerationStructure => {
            let words = SCENE.as_flattened().iter().map(|x| x.to_bits());
            let words = print_words(&words.collect::<Vec<_>>());
            let _ = writeln!(text, "acceleration-structure {path}{words}");
        }
        Value::Aggregate(fields) => {
            for (index, field) in fields.iter().enumerate() {
                let step = field.name.clone().unwrap_or(format!("#{index}"));
                print_input(text, &format!("{path}.{step}"), &field.input)?;
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                print_input(text, &format!("{path}[{index}]"), item)?;
            }
        }
        Value::Object { type_name, content } => {
            let name = type_name.as_deref().map_or("-".to_string(), compact);
            let _ = writeln!(text, "object {path} {name}");
            print_input(text, path, content)?;
        }
        Value::Specialize { types, content } => {
            let types: Vec<String> = types.iter().map(|name| compact(name)).collect();
            let _ = writeln!(text, "specialize {path} {}", types.join(" "));
            print_input(text, path, content)?;
        }
    }
    Ok(())
}

/// Removes the spaces of a type, because a space ends a word of the job file.
fn compact(name: &str) -> String {
    name.split_whitespace().collect()
}

fn print_words(words: &[u32]) -> String {
    words.iter().map(|word| format!(" {word:x}")).collect()
}

fn print_sampler(text: &mut String, path: &str, is_point: bool, compares: bool) {
    let filter = if is_point { "point" } else { "linear" };
    let _ = writeln!(
        text,
        "sampler {path} {filter} {}",
        if compares { "compare" } else { "plain" }
    );
}

fn print_texture(text: &mut String, path: &str, texture: &Texture) -> Result<(), String> {
    let image = Image::new(texture)?;
    let shape = match texture.dimension {
        _ if texture.is_cube => "cube",
        1 => "1d",
        2 => "2d",
        _ => "3d",
    };
    let layers = match texture.array_length {
        0 => "-".to_string(),
        _ => image.layers.to_string(),
    };
    let _ = writeln!(
        text,
        "texture {path} {shape} {} {layers} {} {} {} {} {}",
        if texture.is_writable { "write" } else { "read" },
        image.size,
        image.mips,
        texture.sample_count,
        texture.format,
        if texture.is_depth { "depth" } else { "plain" },
    );
    for layer in 0..image.layers {
        for mip in 0..image.mips {
            let texels = (image.size >> mip).pow(image.dimension as u32);
            let start = image.offset([0; 3], layer, mip).unwrap_or_default();
            let mut words = Vec::new();
            for index in 0..texels {
                let bytes = image.load(Some(start + index * image.texel_size()));
                let used = bytes.len() / 4 * image.format.channels;
                let (parts, _) = bytes[..used].as_chunks::<4>();
                words.extend(parts.iter().map(|part| u32::from_le_bytes(*part)));
            }
            let _ = writeln!(text, "texels {path} {layer} {mip}{}", print_words(&words));
        }
    }
    Ok(())
}

/// An output buffer that `slagc` printed.
#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    /// The element type, or `None` for something that is not a number.
    pub scalar: Option<String>,
    pub words: Vec<u32>,
}

/// Splits the standard output of `slagc` into the text of the shader and the `output` lines at the end.
pub fn parse_outputs(stdout: &str) -> Result<(String, Vec<Output>), String> {
    let lines: Vec<&str> = stdout.lines().collect();
    let is_text = |line: &&str| !line.starts_with("output ");
    let start = lines.iter().rposition(is_text).map_or(0, |last| last + 1);
    let mut outputs = Vec::new();
    for line in &lines[start..] {
        let mut words = line.split_whitespace().skip(2);
        let scalar = words
            .next()
            .ok_or(format!("`{line}` has no element type"))?;
        let words: Result<Vec<u32>, _> = words.map(|word| u32::from_str_radix(word, 16)).collect();
        outputs.push(Output {
            scalar: (scalar != "-").then(|| scalar.to_string()),
            words: words.map_err(|error| format!("bad word in an output line: {error}"))?,
        });
    }
    let text = lines[..start]
        .iter()
        .map(|line| format!("{line}\n"))
        .collect();
    Ok((text, outputs))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{directive, test_input};

    fn read(line: &str) -> Options {
        let directive = directive::parse("a.slang", line).unwrap().remove(0);
        options(&directive, "a.slang").unwrap()
    }

    #[test]
    fn reads_the_options_of_a_compute_test() {
        let line = "//TEST:COMPARE_COMPUTE:-vk -output-using-type -profile cs_6_0 -xslang -DX -Xdxc -Vd -Xslang... -g -O1 -X. -compute-dispatch 4,2,1 -source-language glsl";
        let options = read(line);
        assert!(options.is_typed && options.pipeline == Pipeline::Compute);
        let expected = ["-DX", "-g", "-O1", "-matrix-layout-row-major"];
        assert_eq!(options.compiler, expected);
        assert_eq!(options.profile.as_deref(), Some("cs_6_0"));
        assert_eq!(options.language.as_deref(), Some("glsl"));
        assert_eq!(options.dispatch, [4, 2, 1]);
        assert_eq!(
            read("//TEST:COMPARE_COMPUTE:-render-feature pointer").missing_on_cpu(),
            None
        );
        let options = read("//TEST:COMPARE_COMPUTE:-render-features pointer,half");
        assert_eq!(options.missing_on_cpu(), Some("half"));
        let on_metal = |line: &str| read(line).missing_on_metal().map(str::to_string);
        assert_eq!(
            on_metal("//TEST:COMPARE_COMPUTE:-render-feature ray-query"),
            None
        );
        assert_eq!(
            on_metal("//TEST:COMPARE_COMPUTE:-render-features ray-query,half").as_deref(),
            Some("half")
        );
        let options = read("//TEST:COMPARE_COMPUTE:-render-features ray-query,half,pointer");
        assert_eq!(options.missing_on_direct3d(), Some("pointer"));
        let pipeline = |line: &str| read(line).pipeline;
        assert_eq!(
            pipeline("//TEST:COMPARE_RENDER_COMPUTE:-vk"),
            Pipeline::Draw
        );
        assert_eq!(
            pipeline("//TEST:COMPARE_COMPUTE_EX:-compute"),
            Pipeline::Compute
        );
        assert_eq!(pipeline("//TEST:COMPARE_COMPUTE_EX:-mesh"), Pipeline::Mesh);
        assert_eq!(pipeline("//TEST:COMPARE_COMPUTE_EX:-task"), Pipeline::Task);
        assert_eq!(pipeline("//TEST:COMPARE_COMPUTE_EX:-rt"), Pipeline::Other);
    }

    #[test]
    fn writes_a_job_file() {
        let lines = "\
//TEST_INPUT: ubuffer(data=[1 q], stride=4):out,name=b
//TEST_INPUT: set c = new C<1, 2>{ x: 2, [1.0] }
//TEST_INPUT: Sampler:name=s
//TEST_INPUT: set scene = AccelerationStructure
//TEST_INPUT: type_conformance A:I = 3";
        let options = read("//TEST:COMPARE_COMPUTE:");
        let text = print(&options, &test_input::parse(lines).unwrap()).unwrap();
        assert_eq!(
            text,
            "\
slag-job 1
entry computeMain
dispatch 1 1 1
conformance A I 3
buffer b 4 3 - - out 1 0 0
address b 1 q
object c C<1,2>
data c.x 2
data c.#1[0] 3f800000
sampler s linear plain
acceleration-structure scene 0 0 3f000000 0 3f800000 3f000000 3f800000 0 3f000000
"
        );
    }

    #[test]
    fn writes_the_texels_of_a_texture() {
        let lines =
            "//TEST_INPUT: Texture2D(size=2, content=gradient, format=RG32Uint, mipMaps=1):name=t";
        let options = read("//TEST:COMPARE_COMPUTE:");
        let text = print(&options, &test_input::parse(lines).unwrap()).unwrap();
        assert!(
            text.contains("texture t 2d read - 2 1 1 RG32Uint plain\n"),
            "{text}"
        );
        assert!(text.ends_with("texels t 0 0 0 0 1 0 0 1 1 1\n"), "{text}");
    }

    #[test]
    fn reads_the_output_of_slagc() {
        let stdout = "output x\nhello\noutput b float 3f800000 0\noutput c.#1 -\n";
        let (text, outputs) = parse_outputs(stdout).unwrap();
        assert_eq!(text, "output x\nhello\n");
        assert_eq!(outputs[0].scalar.as_deref(), Some("float"));
        assert_eq!(outputs[0].words, [0x3f80_0000, 0]);
        assert_eq!(outputs[1].words, []);
        assert!(parse_outputs("output b float xyz").is_err());
    }
}
