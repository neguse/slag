//! Reads the text file that says what a shader gets and what is shown of it afterwards.

use slag_base::List;
use slag_interp::{
    Address, Compare, Filter, Geometry, Image, Instance, Primitives, Sampler, Scene,
};
use slag_ir::{Format, TexShape};
use std::collections::BTreeMap;

use crate::{Stop, lacking, wrong};

/// Something that a shader can be given, by its name in the plan.
pub enum Thing {
    Buffer(Vec<u8>),
    /// A buffer that is read and written as texels.
    View {
        buffer: String,
        format: Format,
    },
    /// A buffer of structures for Direct3D, which counts in another buffer.
    Elements {
        buffer: String,
        counter: Option<String>,
    },
    Texture(Image),
    Sampler(Sampler),
    Scene(Scene),
}

/// Where the host puts something for the shader.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Slot {
    /// Vulkan and WebGPU: the set, the binding, and the element in it.
    Descriptor(u32, u32, u32),
    /// Direct3D: the letter of the class, the space, and the number.
    Register(char, u32, u32),
    /// Metal: the letter of the class, which the resource decides, and the number.
    Argument(char, u32),
}

/// What a plan writes into a buffer because the shader finds something through it.
pub enum Link {
    /// An address with a distance behind it. On Metal it can also stand for a texture or a sampler.
    Address { to: String, distance: u64 },
    /// The number of a descriptor in the heap of Direct3D.
    Number(u64),
}

#[derive(Default)]
pub struct Plan {
    pub things: BTreeMap<String, Thing>,
    /// By the buffer and the place in it.
    pub links: BTreeMap<(String, u64), Link>,
    /// The descriptors that have a number, in the order of these numbers.
    pub heap: Vec<String>,
    /// The file with the program.
    pub program: String,
    pub groups: [u32; 3],
    /// Vulkan has one place for a texture and its sampler, so there can be two.
    pub slots: BTreeMap<Slot, Vec<String>>,
    pub pushed: Option<String>,
    pub shown: Vec<String>,
    /// Whether the text that the shader prints is wanted.
    pub shows_text: bool,
}

/// The words of a line.
struct Words<'a> {
    line: &'a str,
    rest: std::str::Split<'a, char>,
}

impl<'a> Words<'a> {
    fn next(&mut self) -> Result<&'a str, Stop> {
        let line = self.line;
        self.rest
            .next()
            .ok_or_else(|| wrong(format!("a word is missing in '{line}'")))
    }
    fn name(&mut self) -> Result<String, Stop> {
        self.next().map(str::to_string)
    }
    fn number<N: std::str::FromStr>(&mut self) -> Result<N, Stop> {
        let word = self.next()?;
        let line = self.line;
        word.parse()
            .map_err(|_| wrong(format!("'{word}' is no number in '{line}'")))
    }
}

pub fn read(text: &str) -> Result<Plan, Stop> {
    let mut plan = Plan::default();
    let mut has_run = false;
    for line in text.lines() {
        let mut words = Words {
            line,
            rest: line.split(' '),
        };
        match words.next()? {
            "buffer" => {
                let name = words.name()?;
                let size: usize = words.number()?;
                let mut bytes = bytes_of(words.rest.next().unwrap_or_default())?;
                bytes.resize(size, 0);
                plan.things.insert(name, Thing::Buffer(bytes));
            }
            "view" => {
                let (name, buffer) = (words.name()?, words.name()?);
                let (format, _) = format_of(words.next()?)?;
                plan.things.insert(name, Thing::View { buffer, format });
            }
            "elements" => {
                let (name, buffer) = (words.name()?, words.name()?);
                // The type in the program says it too, and that is what the shader goes by.
                let _stride: u64 = words.number()?;
                let counter = words.rest.next().map(str::to_string);
                plan.things
                    .insert(name, Thing::Elements { buffer, counter });
            }
            "texture" => {
                let name = words.name()?;
                let image = texture(&mut words)?;
                plan.things.insert(name, Thing::Texture(image));
            }
            "texels" => {
                let name = words.next()?;
                let (layer, level) = (words.number()?, words.number()?);
                let bytes = bytes_of(words.next()?)?;
                let Some(Thing::Texture(image)) = plan.things.get_mut(name) else {
                    return Err(wrong(format!("there is no texture '{name}'")));
                };
                fill(image, layer, level, &bytes)?;
            }
            "sampler" => {
                let name = words.name()?;
                let sampler = sampler(words.rest)?;
                plan.things.insert(name, Thing::Sampler(sampler));
            }
            "scene" => {
                let name = words.name()?;
                let scene = scene(&bytes_of(words.next()?)?);
                plan.things.insert(name, Thing::Scene(scene));
            }
            "address" => {
                let place = (words.name()?, words.number()?);
                let to = words.name()?;
                let distance = match words.rest.next() {
                    Some(_) => return Err(lacking("an address with a distance")),
                    None => 0,
                };
                plan.links.insert(place, Link::Address { to, distance });
            }
            "handle" => {
                let place = (words.name()?, words.number()?);
                let _class = words.next()?;
                let number = plan.heap.len() as u64;
                plan.heap.push(words.name()?);
                plan.links.insert(place, Link::Number(number));
            }
            "program" => {
                let _name = words.next()?;
                plan.program = words.name()?;
            }
            "compute" => {
                let (_job, _program) = (words.next()?, words.next()?);
                plan.groups = [words.number()?, words.number()?, words.number()?];
            }
            "set" => {
                let _job = words.next()?;
                let (slot, name) = match words.next()? {
                    "c" => {
                        let (number, name) = (words.number()?, words.name()?);
                        (Slot::Argument(plan.argument(&name)?, number), name)
                    }
                    class @ ("b" | "t" | "u" | "s") => {
                        let (number, space) = (words.number()?, words.number()?);
                        let class = class.chars().next().unwrap_or_default();
                        (Slot::Register(class, space, number), words.name()?)
                    }
                    set => {
                        let set = set.parse();
                        let set = set.map_err(|_| wrong(format!("no class in '{line}'")))?;
                        let slot = Slot::Descriptor(set, words.number()?, words.number()?);
                        (slot, words.name()?)
                    }
                };
                plan.slots.entry(slot).or_default().push(name);
            }
            "push" => {
                let _job = words.next()?;
                plan.pushed = Some(words.name()?);
            }
            "run" => has_run = true,
            "show" => plan.shown.push(words.name()?),
            "text" => plan.shows_text = true,
            kind @ ("draw" | "mesh" | "amplify" | "attribute" | "target") => {
                return Err(lacking(format!("'{kind}', because only compute shaders")));
            }
            kind => return Err(wrong(format!("'{kind}' is no command of a plan"))),
        }
    }
    match has_run && !plan.program.is_empty() {
        true => Ok(plan),
        false => Err(wrong("the plan runs no program")),
    }
}

impl Plan {
    pub fn thing(&self, name: &str) -> Result<&Thing, Stop> {
        let found = self.things.get(name);
        found.ok_or_else(|| wrong(format!("nothing has the name '{name}'")))
    }
    /// The letter of the class of arguments of a Metal function that something belongs to.
    fn argument(&self, name: &str) -> Result<char, Stop> {
        Ok(match self.thing(name)? {
            Thing::Buffer(_) | Thing::Elements { .. } | Thing::Scene(_) => 'b',
            Thing::Texture(_) | Thing::View { .. } => 't',
            Thing::Sampler(_) => 's',
        })
    }
}

fn bytes_of(hex: &str) -> Result<Vec<u8>, Stop> {
    let (pairs, rest) = hex.as_bytes().as_chunks::<2>();
    let digit = |d: u8| char::from(d).to_digit(16).map(|d| d as u8);
    let bytes = pairs
        .iter()
        .map(|[high, low]| Some(digit(*high)? << 4 | digit(*low)?));
    match (bytes.collect(), rest) {
        (Some(bytes), []) => Ok(bytes),
        _ => Err(wrong("the data is not made of hexadecimal bytes")),
    }
}

/// The format with a name such as `rgba16float`, and whether its colors lie on the curve of sRGB.
fn format_of(name: &str) -> Result<(Format, bool), Stop> {
    let ends = [
        ("unorm_srgb", ""),
        ("unorm", ""),
        ("snorm", "_snorm"),
        ("uint", "ui"),
        ("sint", "i"),
        ("float", "f"),
    ];
    let found = ends.iter().find_map(|(end, own)| {
        let base = name.strip_suffix(end)?;
        let base = base.replace("depth", "r").replace("bgra", "rgba");
        let own = match &*base {
            "rg11b10" => "r11g11b10f".to_string(),
            base => format!("{base}{own}"),
        };
        Format::from_name(&own)
    });
    let format = found.ok_or_else(|| lacking(format!("the format '{name}'")))?;
    Ok((format, name.ends_with("_srgb")))
}

fn texture(words: &mut Words) -> Result<Image, Stop> {
    let shape = match words.next()? {
        "1d" => TexShape::D1,
        "2d" => TexShape::D2,
        "3d" => TexShape::D3,
        "cube" => TexShape::Cube,
        shape => return Err(wrong(format!("no texture has the shape '{shape}'"))),
    };
    let name = words.next()?;
    let (format, srgb) = format_of(name)?;
    if name.starts_with("bgra") {
        return Err(lacking("texels that begin with the blue channel"));
    }
    let size = [words.number()?, words.number()?, words.number()?];
    let layers = match (words.next()?, shape) {
        ("-", TexShape::Cube) => 6,
        ("-", _) => 1,
        (n, _) => n
            .parse()
            .map_err(|_| wrong(format!("a texture cannot have '{n}' layers")))?,
    };
    let (levels, samples) = (words.number()?, words.number()?);
    let image = Image::new(shape, format, size, layers, levels, samples);
    let mut image = image.ok_or_else(|| wrong(format!("no texture is like '{}'", words.line)))?;
    image.srgb = srgb;
    Ok(image)
}

/// Writes one layer of one level, whose texels lie in the order in which an [`Image`] has them.
fn fill(image: &mut Image, layer: u32, level: u32, bytes: &[u8]) -> Result<(), Stop> {
    let (start, end) = (image.level_start(level), image.level_start(level + 1));
    let of_layer = start.zip(end).and_then(|(start, end)| {
        let size = (end - start) / u64::from(image.layers);
        let at = usize::try_from(start + u64::from(layer) * size).ok()?;
        Some(at..at + usize::try_from(size).ok()?)
    });
    let fits = layer < image.layers && level < image.levels;
    let place = of_layer
        .filter(|place| fits && place.len() == bytes.len())
        .and_then(|place| image.texels.get_mut(place));
    match place {
        Some(place) => place.copy_from_slice(bytes),
        None => {
            let what = format!("the texels do not fill layer {layer} of level {level}");
            return Err(wrong(what));
        }
    }
    Ok(())
}

fn sampler<'a>(words: impl Iterator<Item = &'a str>) -> Result<Sampler, Stop> {
    let mut sampler = Sampler::default();
    for word in words {
        let filter = match word {
            "linear" => Some(Filter::Linear),
            "point" => Some(Filter::Nearest),
            _ => None,
        };
        let address = match word {
            "repeat" => Some(Address::Wrap),
            "clamp" => Some(Address::Clamp),
            "mirror" => Some(Address::Mirror),
            _ => None,
        };
        let compare = match word {
            "never" => Some(Compare::Never),
            "less" => Some(Compare::Less),
            "equal" => Some(Compare::Equal),
            "lessequal" => Some(Compare::LessEqual),
            "greater" => Some(Compare::Greater),
            "notequal" => Some(Compare::NotEqual),
            "greaterequal" => Some(Compare::GreaterEqual),
            "always" => Some(Compare::Always),
            _ => None,
        };
        if let Some(filter) = filter {
            (sampler.min, sampler.mag, sampler.mip) = (filter, filter, filter);
        } else if let Some(address) = address {
            sampler.address = [address; 3];
        } else if let Some(compare) = compare {
            sampler.compare = compare;
        } else {
            return Err(wrong(format!("'{word}' says nothing about a sampler")));
        }
    }
    Ok(sampler)
}

/// Triangles with these corners, which are opaque and have two sides. One instance shows them where they are.
fn scene(bytes: &[u8]) -> Scene {
    let (words, _) = bytes.as_chunks::<4>();
    let numbers: Vec<f32> = words.iter().map(|w| f32::from_le_bytes(*w)).collect();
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
    Scene {
        models: List::from([List::from([geometry])]),
        instances: List::from([instance]),
    }
}
