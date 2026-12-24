//! Textures and samplers, and how they are read.
//!
//! Weights are computed in 64 bits. Hardware uses only 8 bits after the point of a texel coordinate, so filtered values differ from it by up to 1/512 of the difference between two texels.

use crate::math::{self, F32, F64, Format as Float};
use crate::scalar::{self, floor, round_even};
use slag_base::List;
use slag_ir::{Format, Scalar, TexShape};

/// Texels with their mip levels.
#[derive(Clone, Debug)]
pub struct Image {
    pub shape: TexShape,
    pub format: Format,
    /// Red, green and blue are stored in the curve of sRGB.
    pub srgb: bool,
    /// Width, height and depth of level 0. The ones that the shape does not have are 1.
    pub size: [u32; 3],
    /// Two-dimensional slices. A cube has six, in the order +X, -X, +Y, -Y, +Z, -Z.
    pub layers: u32,
    pub levels: u32,
    pub samples: u32,
    /// All levels one after the other, the largest first. A level holds its layers, a layer its depth slices, a slice its rows, and a pixel its samples.
    pub texels: List<u8>,
}

/// How the numbers of a format are stored.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Class {
    Float,
    Unorm,
    Snorm,
    Uint,
    Sint,
}

/// The class of a format and the bits of each of its components. The first component is in the lowest bits.
fn describe(f: Format) -> Option<(Class, [u32; 4])> {
    let name = f.name();
    let (class, base) = [
        ("_snorm", Class::Snorm),
        ("ui", Class::Uint),
        ("i", Class::Sint),
        ("f", Class::Float),
    ]
    .into_iter()
    .find_map(|(end, class)| Some((class, name.strip_suffix(end)?)))
    .unwrap_or((Class::Unorm, name));
    let bits = match base {
        "r11f_g11f_b10" => [11, 11, 10, 0],
        "rgb10_a2" => [10, 10, 10, 2],
        _ => {
            let digits = base.trim_start_matches(|c: char| c.is_ascii_alphabetic());
            let n: u32 = digits.parse().ok()?;
            let count = base.len() - digits.len();
            [0, 1, 2, 3].map(|i| if i < count { n } else { 0 })
        }
    };
    Some((class, bits))
}

/// Floats of 11 and 10 bits have the exponent of a 16-bit float and no sign.
const F11: Float = Float::new(7, 5);
const F10: Float = Float::new(6, 5);

fn read_float(bits: u32, v: u64) -> u64 {
    match bits {
        32 => v,
        16 => scalar::cast(Scalar::F16, Scalar::F32, v),
        11 => math::convert(F11, F32, v),
        _ => math::convert(F10, F32, v),
    }
}

fn write_float(bits: u32, v: u64) -> u64 {
    let positive = if f32::from_bits(v as u32) < 0.0 {
        0
    } else {
        v & !(1 << 31)
    };
    match bits {
        32 => v,
        16 => scalar::cast(Scalar::F32, Scalar::F16, v),
        11 => math::convert(F32, F11, positive),
        _ => math::convert(F32, F10, positive),
    }
}

fn f64_pow(x: f64, y: f64) -> f64 {
    f64::from_bits(math::pow(F64, x.to_bits(), y.to_bits()))
}

fn from_srgb(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        f64_pow((c + 0.055) / 1.055, 2.4)
    }
}

fn to_srgb(c: f64) -> f64 {
    if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * f64_pow(c, 1.0 / 2.4) - 0.055
    }
}

/// Where a texel lies.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Texel {
    pub level: u32,
    pub layer: u32,
    pub at: [u32; 3],
    pub sample: u32,
}

impl Image {
    /// An image full of zeros. `None` when the format is unknown or the sizes make no sense together.
    pub fn new(
        shape: TexShape,
        format: Format,
        size: [u32; 3],
        layers: u32,
        levels: u32,
        samples: u32,
    ) -> Option<Image> {
        let mut image = Image {
            shape,
            format,
            srgb: false,
            size,
            layers,
            levels,
            samples,
            texels: List::new(),
        };
        let used = shape.texel_coords() as usize;
        let sensible = describe(format).is_some()
            && size.iter().all(|&s| s > 0 && s <= 1 << 28)
            && size[used..].iter().all(|&s| s == 1)
            && layers > 0
            && samples > 0
            && levels > 0
            && levels <= 32 - size.iter().fold(0, |a, b| a | b).leading_zeros()
            && (shape != TexShape::Cube || (layers.is_multiple_of(6) && size[0] == size[1]));
        if !sensible {
            return None;
        }
        // The size is computed without overflow before anything is allocated.
        let bytes = image.level_start(levels)?;
        image.texels.resize(usize::try_from(bytes).ok()?, 0);
        Some(image)
    }

    pub fn class(&self) -> Class {
        describe(self.format).map_or(Class::Float, |(c, _)| c)
    }

    fn texel_bytes(&self) -> u64 {
        describe(self.format).map_or(1, |(_, bits)| bits.iter().sum::<u32>() as u64 / 8)
    }

    pub fn level_size(&self, level: u32) -> [u32; 3] {
        self.size.map(|s| s.checked_shr(level).unwrap_or(0).max(1))
    }

    /// The offset of the first byte of a level. That of the level after the last is the size of the whole image.
    pub fn level_start(&self, level: u32) -> Option<u64> {
        let mut at = 0u64;
        for l in 0..level {
            let texels = self
                .level_size(l)
                .iter()
                .try_fold(1u64, |n, &s| n.checked_mul(s as u64))?;
            let all = texels
                .checked_mul(self.layers as u64)?
                .checked_mul(self.samples as u64)?;
            at = at.checked_add(all.checked_mul(self.texel_bytes())?)?;
        }
        Some(at)
    }

    /// The offset of the first byte of a texel, if it exists.
    pub fn texel_start(&self, t: Texel) -> Option<usize> {
        let size = self.level_size(t.level);
        let inside = t.level < self.levels
            && t.layer < self.layers
            && t.sample < self.samples
            && (0..3).all(|i| t.at[i] < size[i]);
        if !inside {
            return None;
        }
        let [w, h, d] = size.map(|s| s as u64);
        let [x, y, z] = t.at.map(|c| c as u64);
        let pixel = ((t.layer as u64 * d + z) * h + y) * w + x;
        let index = pixel * self.samples as u64 + t.sample as u64;
        usize::try_from(self.level_start(t.level)? + index * self.texel_bytes()).ok()
    }

    /// The four components of a texel: bits of a 32-bit float, or an integer. Missing ones are 0, 0 and 1.
    pub fn read(&self, t: Texel) -> Option<[u64; 4]> {
        let start = self.texel_start(t)?;
        let (class, bits) = describe(self.format)?;
        let mut word = [0; 16];
        let len = self.texel_bytes() as usize;
        word[..len].copy_from_slice(self.texels.get(start..start + len)?);
        let mut rest = u128::from_le_bytes(word);
        let one = if matches!(class, Class::Uint | Class::Sint) {
            1
        } else {
            F32.one()
        };
        let mut out = [0, 0, 0, one];
        for (i, &b) in bits.iter().enumerate().filter(|(_, b)| **b > 0) {
            let field = rest as u64 & (u64::MAX >> (64 - b));
            rest >>= b;
            let signed = (field << (64 - b)) as i64 >> (64 - b);
            let real = |x: f64| scalar::from_f64(Scalar::F32, x);
            out[i] = match class {
                Class::Float => read_float(b, field),
                Class::Unorm if self.srgb && i < 3 => real(from_srgb(scalar::from_unorm(field, b))),
                Class::Unorm => real(scalar::from_unorm(field, b)),
                Class::Snorm => real(scalar::from_snorm(signed, b)),
                Class::Uint => field,
                Class::Sint => signed as u64,
            };
        }
        Some(out)
    }

    /// Stores four components, in the form that [`Image::read`] gives. Says whether the texel exists.
    pub fn write(&mut self, t: Texel, v: [u64; 4]) -> bool {
        let (Some(start), Some((class, bits))) = (self.texel_start(t), describe(self.format))
        else {
            return false;
        };
        let (mut word, mut shift) = (0u128, 0);
        for (i, &b) in bits.iter().enumerate().filter(|(_, b)| **b > 0) {
            let real = scalar::to_f64(Scalar::F32, v[i]);
            let field = match class {
                Class::Float => write_float(b, v[i]),
                Class::Unorm if self.srgb && i < 3 => {
                    scalar::to_unorm(to_srgb(real.clamp(0.0, 1.0)), b)
                }
                Class::Unorm => scalar::to_unorm(real, b),
                Class::Snorm => scalar::to_snorm(real, b),
                // Integers that do not fit take the nearest value.
                Class::Uint => v[i].min(u64::MAX >> (64 - b)),
                Class::Sint => {
                    let limit = i64::MAX >> (64 - b);
                    (v[i] as i64).clamp(-limit - 1, limit) as u64
                }
            };
            word |= ((field & (u64::MAX >> (64 - b))) as u128) << shift;
            shift += b;
        }
        let len = self.texel_bytes() as usize;
        match self.texels.get_mut(start..start + len) {
            Some(place) => {
                place.copy_from_slice(&word.to_le_bytes()[..len]);
                true
            }
            None => false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Filter {
    #[default]
    Nearest,
    Linear,
}

/// What a coordinate outside of 0 to 1 means.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Address {
    #[default]
    Wrap,
    Mirror,
    Clamp,
    Border,
    MirrorOnce,
}

/// `reference OP texel`
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Compare {
    #[default]
    Never,
    Less,
    Equal,
    LessEqual,
    Greater,
    NotEqual,
    GreaterEqual,
    Always,
}

/// How the texels under a filter become one value.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Reduction {
    #[default]
    Average,
    Min,
    Max,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sampler {
    pub min: Filter,
    pub mag: Filter,
    pub mip: Filter,
    pub address: [Address; 3],
    pub border: [f32; 4],
    pub compare: Compare,
    pub reduction: Reduction,
    pub lod_bias: f32,
    pub min_lod: f32,
    pub max_lod: f32,
    /// 1 turns anisotropic filtering off.
    pub max_anisotropy: u32,
}

impl Default for Sampler {
    fn default() -> Self {
        Sampler {
            min: Filter::Nearest,
            mag: Filter::Nearest,
            mip: Filter::Nearest,
            address: [Address::Wrap; 3],
            border: [0.0; 4],
            compare: Compare::Never,
            reduction: Reduction::Average,
            lod_bias: 0.0,
            min_lod: 0.0,
            max_lod: 1000.0,
            max_anisotropy: 1,
        }
    }
}

/// Which level a lookup uses.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lod {
    Given(f64),
    /// Computed from how far the coordinate moves to the next pixel in x and y, plus a bias.
    Moves([f64; 3], [f64; 3], f64),
}

/// One lookup with normalized coordinates.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lookup {
    pub coord: [f64; 3],
    pub layer: f64,
    pub reference: Option<f64>,
    pub lod: Lod,
    pub offset: [i64; 3],
    pub min_level: f64,
}

/// The face of a cube that a direction hits, and the place there between 0 and 1.
fn cube_face(d: [f64; 3]) -> (u32, [f64; 3]) {
    let [x, y, z] = d;
    let (ax, ay, az) = (x.abs(), y.abs(), z.abs());
    let (face, s, t, m) = if az >= ax && az >= ay {
        if z < 0.0 {
            (5, -x, -y, az)
        } else {
            (4, x, -y, az)
        }
    } else if ay >= ax {
        if y < 0.0 {
            (3, x, -z, ay)
        } else {
            (2, x, z, ay)
        }
    } else if x < 0.0 {
        (1, z, -y, ax)
    } else {
        (0, -z, -y, ax)
    };
    (face, [0.5 * (s / m + 1.0), 0.5 * (t / m + 1.0), 0.0])
}

/// The direction that hits a face at a place from -1 to 1. Beyond that range it hits a neighbour.
fn cube_direction(face: u32, s: f64, t: f64) -> [f64; 3] {
    match face {
        0 => [1.0, -t, -s],
        1 => [-1.0, -t, s],
        2 => [s, 1.0, t],
        3 => [s, -1.0, -t],
        4 => [s, -t, 1.0],
        _ => [-s, -t, -1.0],
    }
}

/// How the place on a face moves when the direction moves.
fn cube_move(d: [f64; 3], by: [f64; 3]) -> [f64; 3] {
    let (face, _) = cube_face(d);
    // Take the direction and its change apart in the same way, without dividing yet.
    let split = |v: [f64; 3]| match face {
        0 => (-v[2], -v[1], v[0]),
        1 => (v[2], -v[1], -v[0]),
        2 => (v[0], v[2], v[1]),
        3 => (v[0], -v[2], -v[1]),
        4 => (v[0], -v[1], v[2]),
        _ => (-v[0], -v[1], -v[2]),
    };
    let ((s, t, m), (ds, dt, dm)) = (split(d), split(by));
    let quotient = |a: f64, da: f64| 0.5 * (da * m - a * dm) / (m * m);
    [quotient(s, ds), quotient(t, dt), 0.0]
}

fn sqrt(x: f64) -> f64 {
    f64::from_bits(math::sqrt(F64, x.to_bits()))
}

fn log2(x: f64) -> f64 {
    f64::from_bits(math::log2(F64, x.to_bits()))
}

/// The texel that a coordinate stands for, or `None` for the border.
fn place(mode: Address, i: i64, size: u32) -> Option<u32> {
    let n = size as i64;
    let inside = match mode {
        Address::Wrap => i.rem_euclid(n),
        Address::Mirror => match i.rem_euclid(2 * n) {
            j if j < n => j,
            j => 2 * n - 1 - j,
        },
        Address::Clamp => i.clamp(0, n - 1),
        Address::Border if (0..n).contains(&i) => i,
        Address::Border => return None,
        Address::MirrorOnce => (if i < 0 { -1 - i } else { i }).clamp(0, n - 1),
    };
    Some(inside as u32)
}

/// What stays the same for all texels of a lookup.
struct Reader<'a> {
    image: &'a Image,
    sampler: &'a Sampler,
    /// The layer, or the first layer of the cube.
    layer: u32,
    face: u32,
    reference: Option<f64>,
}

impl Reader<'_> {
    /// One texel of a level by its unlimited coordinate. The result of a comparison takes the place of the texel.
    /// `None` is the corner of a cube, where no texel exists.
    fn texel(&self, level: u32, at: [i64; 3]) -> Option<[f64; 4]> {
        let size = self.image.level_size(level);
        let mut found = [0; 3];
        let mut layer = self.layer;
        let mut border = false;
        if self.image.shape == TexShape::Cube {
            let n = size[0] as i64;
            let out = at[..2].iter().filter(|c| !(0..n).contains(c)).count();
            if out == 2 {
                return None;
            }
            let mut face = self.face;
            found = [
                at[0].clamp(0, n - 1) as u32,
                at[1].clamp(0, n - 1) as u32,
                0,
            ];
            if out == 1 {
                let middle = |c: i64| (2 * c + 1) as f64 / n as f64 - 1.0;
                let (next, place) = cube_face(cube_direction(face, middle(at[0]), middle(at[1])));
                face = next;
                found = place.map(|c| (floor(c * n as f64) as i64).clamp(0, n - 1) as u32);
                found[2] = 0;
            }
            layer += face;
        } else {
            for i in 0..self.image.shape.coords() as usize {
                match place(self.sampler.address[i], at[i], size[i]) {
                    Some(c) => found[i] = c,
                    None => border = true,
                }
            }
        }
        let texel = Texel {
            level,
            layer,
            at: found,
            sample: 0,
        };
        let value = match border {
            true => self.sampler.border.map(f64::from),
            false => {
                let class = self.image.class();
                let number = |c| match class {
                    Class::Uint => c as f64,
                    Class::Sint => c as i64 as f64,
                    _ => scalar::to_f64(Scalar::F32, c),
                };
                let texel = self.image.read(texel);
                texel.map_or([0.0; 4], |v| v.map(number))
            }
        };
        Some(match self.reference {
            None => value,
            Some(r) => {
                // A depth without a sign cannot be beyond 1, so neither can what it is compared with.
                let r = if self.image.class() == Class::Unorm {
                    r.clamp(0.0, 1.0)
                } else {
                    r
                };
                let t = value[0];
                let passed = match self.sampler.compare {
                    Compare::Never => false,
                    Compare::Less => r < t,
                    Compare::Equal => r == t,
                    Compare::LessEqual => r <= t,
                    Compare::Greater => r > t,
                    Compare::NotEqual => r != t,
                    Compare::GreaterEqual => r >= t,
                    Compare::Always => true,
                };
                [passed as u32 as f64, 0.0, 0.0, 1.0]
            }
        })
    }

    fn level(&self, level: u32, filter: Filter, coord: [f64; 3], offset: [i64; 3]) -> [f64; 4] {
        let size = self.image.level_size(level);
        let axes = self.image.shape.texel_coords() as usize;
        let (mut first, mut part) = ([0i64; 3], [0.0; 3]);
        for i in 0..axes {
            let x = coord[i] * size[i] as f64 - if filter == Filter::Linear { 0.5 } else { 0.0 };
            first[i] = (floor(x) as i64).saturating_add(offset[i]);
            part[i] = if x.is_finite() { x - floor(x) } else { 0.0 };
        }
        if filter == Filter::Nearest {
            let n = size[0] as i64 - 1;
            if self.image.shape == TexShape::Cube {
                first = first.map(|c| c.clamp(0, n));
            }
            return self.texel(level, first).unwrap_or([0.0; 4]);
        }
        let mut texels = [([0.0; 4], 0.0); 8];
        let (mut missing, mut found) = (None, 0);
        for (k, slot) in texels.iter_mut().enumerate().take(1 << axes) {
            let mut at = first;
            let mut weight = 1.0;
            for i in 0..axes {
                let upper = k >> i & 1 == 1;
                at[i] = at[i].saturating_add(upper as i64);
                weight *= if upper { part[i] } else { 1.0 - part[i] };
            }
            match self.texel(level, at) {
                Some(t) => {
                    *slot = (t, weight);
                    found += 1;
                }
                None => {
                    missing = Some(weight);
                    slot.1 = -1.0;
                }
            }
        }
        // Three faces meet at a corner of a cube, so the fourth texel is the mean of the other three.
        if let Some(weight) = missing {
            for t in texels.iter_mut().take(1 << axes).filter(|t| t.1 >= 0.0) {
                t.1 += weight / found as f64;
            }
        }
        let used = || texels.iter().take(1 << axes).filter(|t| t.1 > 0.0);
        let mut out = [0.0; 4];
        for (c, out) in out.iter_mut().enumerate() {
            let values = used().map(|t| t.0[c]);
            *out = match self.sampler.reduction {
                Reduction::Average => used().map(|t| t.0[c] * t.1).sum(),
                Reduction::Min => values.fold(f64::INFINITY, |a, b| if b < a { b } else { a }),
                Reduction::Max => values.fold(f64::NEG_INFINITY, |a, b| if b > a { b } else { a }),
            };
        }
        out
    }
}

/// The level that a lookup asks for, before it is limited to those that exist. Also how many places along which line an anisotropic filter reads.
fn wanted_level(image: &Image, sampler: &Sampler, l: &Lookup) -> (f64, u32, [f64; 3]) {
    let (dx, dy, bias) = match l.lod {
        Lod::Given(level) => return (level + sampler.lod_bias as f64, 1, [0.0; 3]),
        Lod::Moves(dx, dy, bias) => (dx, dy, bias + sampler.lod_bias as f64),
    };
    let on_face = |d: [f64; 3]| match image.shape {
        TexShape::Cube => cube_move(l.coord, d),
        _ => d,
    };
    let (dx, dy) = (on_face(dx), on_face(dy));
    let axes = image.shape.texel_coords() as usize;
    let length = |d: [f64; 3]| {
        let square = (0..axes)
            .map(|i| d[i] * image.size[i] as f64)
            .map(|x| x * x);
        sqrt(square.sum())
    };
    let (a, b) = (length(dx), length(dy));
    let (long, short, line) = if a >= b { (a, b, dx) } else { (b, a, dy) };
    let most = sampler.max_anisotropy.clamp(1, 16) as f64;
    if most == 1.0 || long == 0.0 || image.shape == TexShape::Cube {
        return (log2(long) + bias, 1, line);
    }
    let ratio = if short * most > long {
        long / short
    } else {
        most
    };
    let places = -floor(-ratio) as u32;
    (log2(long / ratio) + bias, places.clamp(1, 16), line)
}

/// Limits a level as the sampler and the instruction say. NaN becomes the lowest level.
fn limited(sampler: &Sampler, l: &Lookup, level: f64) -> f64 {
    let low = (sampler.min_lod as f64).max(l.min_level);
    let high = (sampler.max_lod as f64).max(low);
    if level > low {
        if level < high { level } else { high }
    } else {
        low
    }
}

/// The level of detail, as it is and limited to the levels that exist.
pub fn level_of_detail(image: &Image, sampler: &Sampler, l: &Lookup) -> (f64, f64) {
    let (level, ..) = wanted_level(image, sampler, l);
    let last = (image.levels - 1) as f64;
    (level, limited(sampler, l, level).clamp(0.0, last))
}

fn reader<'a>(image: &'a Image, sampler: &'a Sampler, l: &Lookup) -> (Reader<'a>, [f64; 3]) {
    let cube = image.shape == TexShape::Cube;
    let count = if cube { image.layers / 6 } else { image.layers };
    let layer = (round_even(l.layer) as i64).clamp(0, count as i64 - 1) as u32;
    let (face, coord) = if cube {
        cube_face(l.coord)
    } else {
        (0, l.coord)
    };
    let reader = Reader {
        image,
        sampler,
        layer: if cube { layer * 6 } else { layer },
        face,
        reference: l.reference,
    };
    (reader, coord)
}

/// Reads a texture through a sampler.
pub fn sample(image: &Image, sampler: &Sampler, l: &Lookup) -> [f64; 4] {
    let (level, places, line) = wanted_level(image, sampler, l);
    let level = limited(sampler, l, level);
    let filter = if level > 0.0 {
        sampler.min
    } else {
        sampler.mag
    };
    let last = (image.levels - 1) as f64;
    let level = level.clamp(0.0, last);
    let (reader, coord) = reader(image, sampler, l);
    let mut sum = [0.0; 4];
    for k in 0..places {
        let along = (k as f64 + 0.5) / places as f64 - 0.5;
        let mut at = coord;
        if places > 1 {
            at = [0, 1, 2].map(|i| coord[i] + line[i] * along);
        }
        let one = |level: f64| reader.level(level as u32, filter, at, l.offset);
        let v = match sampler.mip {
            Filter::Nearest => one(floor(level + 0.5).min(last)),
            Filter::Linear => {
                let (low, part) = (floor(level), level - floor(level));
                let a = one(low);
                if part == 0.0 {
                    a
                } else {
                    let b = one((low + 1.0).min(last));
                    [0, 1, 2, 3].map(|i| match sampler.reduction {
                        Reduction::Average => a[i] * (1.0 - part) + b[i] * part,
                        Reduction::Min => {
                            if b[i] < a[i] {
                                b[i]
                            } else {
                                a[i]
                            }
                        }
                        Reduction::Max => {
                            if b[i] > a[i] {
                                b[i]
                            } else {
                                a[i]
                            }
                        }
                    })
                }
            }
        };
        sum = [0, 1, 2, 3].map(|i| sum[i] + v[i]);
    }
    sum.map(|c| c / places as f64)
}

/// The four texels of the first level that a linear filter would use, in the order of the language: from the lower left one against the clock.
///
/// With four offsets, each gives the texel at the upper left of its own square.
pub fn gather(
    image: &Image,
    sampler: &Sampler,
    l: &Lookup,
    component: usize,
    offsets: Option<[[i64; 3]; 4]>,
) -> [f64; 4] {
    let (reader, coord) = reader(image, sampler, l);
    let size = image.level_size(0);
    let first = [0, 1].map(|i| floor(coord[i] * size[i] as f64 - 0.5) as i64);
    let corner = |k: usize| {
        let (step, offset) = match offsets {
            Some(all) => ([0, 0], all[k]),
            None => ([[0, 1], [1, 1], [1, 0], [0, 0]][k], l.offset),
        };
        let at = [0, 1].map(|i| first[i].saturating_add(step[i]).saturating_add(offset[i]));
        reader.texel(0, [at[0], at[1], 0])
    };
    let texels = [0, 1, 2, 3].map(corner);
    let others: f64 = texels.iter().flatten().map(|t| t[component]).sum();
    texels.map(|t| t.map_or(others / 3.0, |t| t[component]))
}
