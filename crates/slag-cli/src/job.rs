//! Runs a compute shader in the interpreter with the inputs of a job file, and prints its output buffers.
//!
//! `slag-conformance` writes the files and describes their format.

use slag::base::{List, Meter};
use slag::interp::{self, Geometry, Image, Instance, Primitives, Sampler, Scene, Texel};
use slag::ir::{Format, Scalar, Stage, TexShape};
use slag::{Bound, ConformanceRequest, EntryRequest, Inputs, Misfit, Output, Request};
use std::fmt::Write;

/// Why a job did not come to its end.
pub enum Failure {
    /// The file asks for something that is not implemented yet.
    Unsupported(String),
    /// The file is wrong, or does not fit the shader.
    Wrong(String),
    Fault(interp::Fault),
}

impl From<Misfit> for Failure {
    fn from(m: Misfit) -> Failure {
        match m {
            Misfit::Wrong(t) => Failure::Wrong(t.as_str().to_string()),
            Misfit::Unsupported(t) => Failure::Unsupported(t.as_str().to_string()),
        }
    }
}

type Result<T> = std::result::Result<T, Failure>;

fn wrong<T>(what: impl Into<String>) -> Result<T> {
    Err(Failure::Wrong(what.into()))
}

/// What a line of the file does to one parameter.
#[derive(Debug, PartialEq)]
enum Input {
    Buffer {
        counter: u32,
        format: Option<String>,
        is_output: bool,
        words: Vec<u32>,
    },
    /// The address of another buffer goes into this one.
    Address {
        word: usize,
        target: String,
    },
    Data(Vec<u32>),
    /// The type of what follows for this place. It only matters for a value of an interface.
    Object(String),
    Texture {
        shape: TexShape,
        layers: u32,
        size: u32,
        levels: u32,
        samples: u32,
        format: String,
    },
    Texels {
        layer: u32,
        level: u32,
        words: Vec<u32>,
    },
    Sampler {
        is_point: bool,
        compares: bool,
    },
    /// The corners of triangles.
    Scene(Vec<u32>),
}

#[derive(Debug, Default, PartialEq)]
pub struct Job {
    entry: String,
    groups: [u32; 3],
    /// The types of the values of interfaces in global parameters.
    global_types: Vec<String>,
    /// The generic arguments of the entry point, then the types of the values of interfaces in its parameters.
    types: Vec<String>,
    conformances: Vec<ConformanceRequest>,
    inputs: Vec<(String, Input)>,
}

impl Job {
    pub fn read(text: &str) -> Result<Job> {
        let mut lines = text.lines();
        if lines.next() != Some("slag-job 1") {
            return wrong("the job file does not start with 'slag-job 1'");
        }
        let mut job = Job::default();
        for line in lines {
            let mut words = Words {
                line,
                rest: line.split(' '),
            };
            let kind = words.next()?;
            let first = words.next()?.to_string();
            let input = match kind {
                "entry" => {
                    job.entry = first;
                    continue;
                }
                "dispatch" => {
                    job.groups = [parse(line, &first)?, words.number()?, words.number()?];
                    continue;
                }
                "global-type" => {
                    job.global_types.push(first);
                    continue;
                }
                "entry-type" => {
                    job.types.push(first);
                    continue;
                }
                "conformance" => {
                    job.conformances.push(ConformanceRequest {
                        module: 0,
                        ty: first.as_str().into(),
                        interface: words.next()?.into(),
                        number: match words.optional()? {
                            Some(n) => Some(parse(line, n)?),
                            None => None,
                        },
                    });
                    continue;
                }
                "object" => Input::Object(words.rest.by_ref().collect::<Vec<_>>().join(" ")),
                "buffer" => {
                    // The size follows from the words, and the stride from the type.
                    let (_stride, _count) = (words.next()?, words.next()?);
                    Input::Buffer {
                        counter: words.optional()?.unwrap_or("0").parse().unwrap_or(0),
                        format: words.optional()?.map(str::to_string),
                        is_output: words.next()? == "out",
                        words: words.all()?,
                    }
                }
                "address" => Input::Address {
                    word: words.number()? as usize,
                    target: words.next()?.to_string(),
                },
                "data" => Input::Data(words.all()?),
                "texture" => {
                    let shape = words.next()?;
                    let _access = words.next()?;
                    let known = TexShape::ALL
                        .into_iter()
                        .find(|s| s.name() == shape && *s != TexShape::Subpass);
                    let Some(shape) = known else {
                        return wrong(format!("no shape '{shape}'"));
                    };
                    let layers = match words.optional()? {
                        Some(n) => parse(line, n)?,
                        None if shape == TexShape::Cube => 6,
                        None => 1,
                    };
                    Input::Texture {
                        shape,
                        layers,
                        size: words.number()?,
                        levels: words.number()?,
                        samples: words.number()?,
                        format: words.next()?.to_string(),
                    }
                }
                "texels" => Input::Texels {
                    layer: words.number()?,
                    level: words.number()?,
                    words: words.all()?,
                },
                "sampler" => Input::Sampler {
                    is_point: words.next()? == "point",
                    compares: words.next()? == "compare",
                },
                "acceleration-structure" => Input::Scene(words.all()?),
                _ => return Err(Failure::Unsupported(format!("'{kind}' in a job"))),
            };
            job.inputs.push((first, input));
        }
        if job.entry.is_empty() {
            return wrong(
                "the job does not say which function runs; add a line 'entry <function>'",
            );
        }
        Ok(job)
    }

    /// Adds to the request what the job says about the program.
    ///
    /// Only the function of the job runs, so the request asks for no other one.
    /// `is_named` tells that the entry points of the request come from `-entry`, which says in which file and for which stage they are.
    pub fn complete(&self, request: &mut Request, is_named: bool) -> Result<()> {
        let texts = |types: &[String]| types.iter().map(|t| t.as_str().into()).collect();
        let name = self.entry.as_str();
        let mut entries = request.entries.iter();
        let (module, stage) = match entries.find(|e| !is_named || e.name.as_str() == name) {
            Some(e) => (e.module, e.stage),
            None if is_named => {
                return wrong(format!(
                    "the job runs '{name}', but no '-entry' names it; leave out '-entry', or write the same function in both"
                ));
            }
            None if request.modules.len() > 1 => {
                return wrong(format!(
                    "nothing says which of the files has '{name}', which the job runs; write '-entry {name}' behind that file"
                ));
            }
            None => (0, None),
        };
        request
            .conformances
            .extend(self.conformances.iter().cloned());
        if let Some(m) = request.modules.iter_mut().next() {
            m.arguments = texts(&self.global_types);
        }
        request.entries = List::from([EntryRequest {
            module,
            name: name.into(),
            // Only a compute shader has groups to dispatch.
            stage: stage.or(Some(Stage::Compute)),
            arguments: texts(&self.types),
        }]);
        Ok(())
    }

    /// Runs the program that the session made for the interpreter. Gives what the standard output has to hold.
    pub fn run(&self, output: &Output) -> Result<String> {
        let Some(mut inputs) = Inputs::new(output, 0) else {
            return wrong("there is no program to run");
        };
        let mut outputs = Vec::new();
        for (path, input) in &self.inputs {
            put(&mut inputs, path, input, &mut outputs)?;
        }
        inputs.clear_rest()?;
        let (options, mut meter) = (interp::Options::default(), Meter::unlimited());
        let report = inputs
            .run(self.groups, &options, &mut meter)
            .map_err(Failure::Fault)?;
        let mut text = report.text.as_str().to_string();
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        for o in outputs {
            let Some(bytes) = inputs.bytes(o.bound.handle) else {
                return wrong(format!("'{}' is no longer there", o.path));
            };
            let scalar = o.bound.scalar.map_or("-", scalar_name);
            let _ = write!(text, "output {} {scalar}", o.path);
            for word in bytes.chunks(4) {
                let mut whole = [0; 4];
                whole[..word.len()].copy_from_slice(word);
                let _ = write!(text, " {:x}", u32::from_le_bytes(whole));
            }
            text.push('\n');
        }
        Ok(text)
    }
}

/// The words of one line.
struct Words<'a> {
    line: &'a str,
    rest: std::str::Split<'a, char>,
}

fn parse(line: &str, word: &str) -> Result<u32> {
    word.parse()
        .or_else(|_| wrong(format!("'{word}' is not a number in '{line}'")))
}

impl<'a> Words<'a> {
    fn next(&mut self) -> Result<&'a str> {
        let next = self.rest.next();
        next.map_or_else(|| wrong(format!("'{}' is too short", self.line)), Ok)
    }
    /// `None` for `-`.
    fn optional(&mut self) -> Result<Option<&'a str>> {
        Ok(Some(self.next()?).filter(|w| *w != "-"))
    }
    fn number(&mut self) -> Result<u32> {
        let word = self.next()?;
        parse(self.line, word)
    }
    /// The rest of the line, which holds 32-bit words.
    fn all(&mut self) -> Result<Vec<u32>> {
        let read = |w: &str| {
            u32::from_str_radix(w, 16)
                .or_else(|_| wrong(format!("'{w}' is not a word in '{}'", self.line)))
        };
        self.rest.by_ref().map(read).collect()
    }
}

fn scalar_name(s: Scalar) -> &'static str {
    match s {
        Scalar::I32 => "int32_t",
        Scalar::U32 => "uint32_t",
        s => s.name(),
    }
}

/// A buffer that is printed after the run.
struct Printed {
    path: String,
    bound: Bound,
}

fn put(inputs: &mut Inputs, path: &str, input: &Input, outputs: &mut Vec<Printed>) -> Result<()> {
    match input {
        Input::Data(words) => inputs.set(path, &bytes_of(words))?,
        Input::Object(name) => inputs.object(path, name)?,
        Input::Address { word, target } => inputs.point(path, *word as u64 * 4, target)?,
        Input::Buffer {
            counter,
            format,
            is_output,
            words,
        } => {
            let format = format.as_deref().map(format_of).transpose()?;
            let bound = inputs.buffer(path, &bytes_of(words), *counter, format)?;
            if *is_output {
                let path = path.to_string();
                outputs.push(Printed { path, bound });
            }
        }
        Input::Texture {
            shape,
            layers,
            size,
            levels,
            samples,
            format,
        } => {
            let used = shape.texel_coords() as usize;
            let size = [0, 1, 2].map(|axis| if axis < used { *size } else { 1 });
            let format = format_of(format)?;
            let image = Image::new(*shape, format, size, *layers, *levels, *samples);
            let Some(image) = image else {
                return wrong(format!("the texture at '{path}' cannot exist"));
            };
            inputs.texture(path, image)?;
        }
        Input::Texels {
            layer,
            level,
            words,
        } => {
            let image = inputs.bound(path)?;
            let Some(image) = image.and_then(|h| inputs.host.image_mut(h)) else {
                return wrong(format!("there is no texture at '{path}'"));
            };
            fill(image, *layer, *level, words);
        }
        Input::Sampler { is_point, compares } => {
            let filter = match is_point {
                true => interp::Filter::Nearest,
                false => interp::Filter::Linear,
            };
            let sampler = Sampler {
                min: filter,
                mag: filter,
                mip: filter,
                compare: match compares {
                    true => interp::Compare::Less,
                    false => interp::Compare::Never,
                },
                ..Sampler::default()
            };
            inputs.sampler(path, sampler)?;
        }
        Input::Scene(words) => {
            let numbers: Vec<f32> = words.iter().map(|w| f32::from_bits(*w)).collect();
            let (points, _) = numbers.as_chunks::<3>();
            let (triangles, _) = points.as_chunks::<3>();
            let geometry = Geometry {
                primitives: Primitives::Triangles(List::from(triangles)),
                is_opaque: true,
            };
            let instance = Instance {
                is_two_sided: true,
                ..Instance::default()
            };
            let scene = Scene {
                models: List::from([List::from([geometry])]),
                instances: List::from([instance]),
            };
            inputs.scene(path, scene)?;
        }
    }
    Ok(())
}

fn bytes_of(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

/// The format with a name such as `RGBA16Float`.
fn format_of(name: &str) -> Result<Format> {
    let start = name.find(|c: char| c.is_ascii_digit()).unwrap_or(0);
    let digits = name[start..].find(|c: char| !c.is_ascii_digit());
    let end = start + digits.unwrap_or(0);
    let channels = match &name[..start] {
        "D" => "r".to_string(),
        "BGRA" => "rgba".to_string(),
        c => c.to_ascii_lowercase(),
    };
    let numbers = match name[end..].trim_start_matches('_') {
        "Float" | "FLOAT" => "f",
        "Uint" | "UINT" => "ui",
        "Sint" | "SINT" => "i",
        _ => "",
    };
    let own = format!("{channels}{}{numbers}", &name[start..end]);
    Format::from_name(&own).ok_or_else(|| Failure::Unsupported(format!("the format '{name}'")))
}

/// Writes one level of a texture, whose words come in the order channel, x, y, z.
fn fill(image: &mut Image, layer: u32, level: u32, words: &[u32]) {
    let size = image.level_size(level);
    let texels = size.iter().product::<u32>() as usize;
    let is_wide = image.format.name().starts_with("r64");
    let channels = (words.len() / texels) >> is_wide as u32;
    let mut rest = words.iter().map(|&w| w as u64);
    let is_signed = image.class() == interp::Class::Sint;
    for z in 0..size[2] {
        for y in 0..size[1] {
            for x in 0..size[0] {
                let mut value = [0; 4];
                for v in value.iter_mut().take(channels) {
                    let low = rest.next().unwrap_or(0);
                    *v = match (is_wide, is_signed) {
                        (true, _) => low | rest.next().unwrap_or(0) << 32,
                        (false, true) => low as u32 as i32 as i64 as u64,
                        (false, false) => low,
                    };
                }
                for sample in 0..image.samples {
                    let at = Texel {
                        level,
                        layer,
                        at: [x, y, z],
                        sample,
                    };
                    image.write(at, value);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_have_the_names_of_the_test_host() {
        let name = |s: &str| format_of(s).ok().map(Format::name);
        assert_eq!(name("RGBA16Float"), Some("rgba16f"));
        assert_eq!(name("D32Float"), Some("r32f"));
        assert_eq!(name("BGRA8Unorm"), Some("rgba8"));
        assert_eq!(name("R64Uint"), Some("r64ui"));
        assert_eq!(name("RGB32Float"), None);
    }
}
