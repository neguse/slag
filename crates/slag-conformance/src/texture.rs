//! Builds the texels of the textures that `TEST_INPUT` lines describe.
//!
//! The patterns follow upstream's `generateTextureData`, because the expected results depend on every texel.

use crate::test_input::{Content, Texture, half_bits, half_value};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Numbers {
    /// A byte that stands for 0 to 1.
    Unorm,
    Float,
    Int,
    Uint,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Format {
    pub channels: usize,
    /// The bytes of one channel.
    pub width: usize,
    pub numbers: Numbers,
}

/// Reads a format name such as `RGBA16Float`.
pub fn format(name: &str) -> Option<Format> {
    let start = name.find(|c: char| c.is_ascii_digit())?;
    let end = start + name[start..].find(|c: char| !c.is_ascii_digit())?;
    let channels = match &name[..start] {
        "R" | "D" => 1,
        "RG" => 2,
        "RGB" => 3,
        "RGBA" | "BGRA" => 4,
        _ => return None,
    };
    let numbers = match &name[end..] {
        "Unorm" => Numbers::Unorm,
        "Float" => Numbers::Float,
        "Sint" => Numbers::Int,
        "Uint" => Numbers::Uint,
        _ => return None,
    };
    let width = match (&name[start..end], numbers) {
        ("8", Numbers::Unorm | Numbers::Int | Numbers::Uint) => 1,
        ("16", Numbers::Float | Numbers::Int | Numbers::Uint) => 2,
        ("32", Numbers::Float | Numbers::Int | Numbers::Uint) => 4,
        ("64", Numbers::Int | Numbers::Uint) => 8,
        _ => return None,
    };
    Some(Format {
        channels,
        width,
        numbers,
    })
}

/// The texels of a texture in memory order: layer, mip level, z, y, x.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub format: Format,
    pub dimension: usize,
    pub is_cube: bool,
    pub size: usize,
    /// Cube faces count as layers.
    pub layers: usize,
    pub mips: usize,
    pub bytes: Vec<u8>,
}

impl Image {
    pub fn new(texture: &Texture) -> Result<Self, String> {
        let format = format(&texture.format)
            .ok_or_else(|| format!("unknown texture format `{}`", texture.format))?;
        if texture.size == 0 {
            return Err("a texture needs at least one texel".into());
        }
        let full = texture.size.ilog2() as usize + 1;
        let mut image = Image {
            format,
            dimension: texture.dimension,
            is_cube: texture.is_cube,
            size: texture.size,
            layers: texture.array_length.max(1) * if texture.is_cube { 6 } else { 1 },
            mips: if texture.mip_count == 0 {
                full
            } else {
                texture.mip_count.min(full)
            },
            bytes: Vec::new(),
        };
        for _ in 0..image.layers {
            for mip in 0..image.mips {
                let size = image.size >> mip;
                let depth = |axis: usize| if axis < image.dimension { size } else { 1 };
                for z in 0..depth(2) {
                    for y in 0..depth(1) {
                        for x in 0..size {
                            let color = color(texture.content, format.numbers, [x, y, z], size);
                            for &byte in &color[..format.channels] {
                                encode(&mut image.bytes, format, byte);
                            }
                        }
                    }
                }
            }
        }
        Ok(image)
    }

    /// The bytes of one texel.
    pub fn texel_size(&self) -> usize {
        self.format.channels * self.format.width
    }

    /// Returns the byte offset of a texel, or nothing outside the texture.
    pub fn offset(&self, at: [usize; 3], layer: usize, mip: usize) -> Option<usize> {
        if layer >= self.layers || mip >= self.mips {
            return None;
        }
        let texels = |mip: usize| (self.size >> mip).pow(self.dimension as u32);
        let size = self.size >> mip;
        if at[..self.dimension]
            .iter()
            .any(|&coordinate| coordinate >= size)
        {
            return None;
        }
        let before: usize = (0..mip).map(texels).sum();
        let chain: usize = (0..self.mips).map(texels).sum();
        let within = match self.dimension {
            1 => at[0],
            2 => at[1] * size + at[0],
            _ => (at[2] * size + at[1]) * size + at[0],
        };
        Some((layer * chain + before + within) * self.texel_size())
    }

    /// Reads the channels of a texel the way a shader sees them, as raw bytes of 32-bit or 64-bit values.
    ///
    /// A missing channel reads as 0, and a missing alpha reads as 1.
    pub fn load(&self, offset: Option<usize>) -> Vec<u8> {
        let Format {
            channels,
            width,
            numbers,
        } = self.format;
        let mut result = Vec::with_capacity(16);
        for channel in 0..4 {
            let raw = offset.filter(|_| channel < channels).map(|offset| {
                let start = offset + channel * width;
                let mut raw = [0; 8];
                raw[..width].copy_from_slice(&self.bytes[start..start + width]);
                raw
            });
            let is_alpha = channel == 3 && offset.is_some();
            let raw = match raw {
                Some(raw) => u64::from_le_bytes(raw),
                None if is_alpha && numbers == Numbers::Float && width == 2 => 0x3c00,
                None if is_alpha && numbers == Numbers::Float => 1f32.to_bits() as u64,
                None if is_alpha && numbers == Numbers::Unorm => 255,
                None => is_alpha as u64,
            };
            let word = match (numbers, width) {
                (_, 8) => {
                    result.extend_from_slice(&raw.to_le_bytes());
                    continue;
                }
                (Numbers::Unorm, _) => (raw as f32 / 255.0).to_bits(),
                (Numbers::Float, 2) => half_value(raw as u16).to_bits(),
                (Numbers::Int, 1) => raw as i8 as i32 as u32,
                (Numbers::Int, 2) => raw as i16 as i32 as u32,
                _ => raw as u32,
            };
            result.extend_from_slice(&word.to_le_bytes());
        }
        result
    }

    /// Finds the nearest texel for a texture coordinate, as slang-rhi's CPU device does.
    pub fn sample_offset(&self, location: &[f32], level: f32) -> Option<usize> {
        let mip = (level.max(0.0) as usize).min(self.mips - 1);
        let last = ((self.size >> mip) - 1) as f32;
        let texel = |coordinate: f32| (coordinate.clamp(0.0, 1.0) * last + 0.5) as usize;
        if self.is_cube {
            let (face, u, v) = cube_face([location[0], location[1], location[2]]);
            let layer = location.get(3).map_or(0, |layer| *layer as usize) * 6 + face;
            return self.offset([texel(u), texel(v), 0], layer, mip);
        }
        let mut at = [0; 3];
        for (index, coordinate) in location[..self.dimension].iter().enumerate() {
            at[index] = texel(*coordinate);
        }
        let layer = location
            .get(self.dimension)
            .map_or(0, |layer| *layer as usize);
        self.offset(at, layer, mip)
    }
}

/// Chooses the face that a direction points at, and the place on it.
fn cube_face([x, y, z]: [f32; 3]) -> (usize, f32, f32) {
    let (face, major, u, v) = if x.abs() >= y.abs() && x.abs() >= z.abs() {
        if x >= 0.0 {
            (0, x, -z, -y)
        } else {
            (1, -x, z, -y)
        }
    } else if y.abs() >= z.abs() {
        if y >= 0.0 {
            (2, y, x, z)
        } else {
            (3, -y, x, -z)
        }
    } else if z >= 0.0 {
        (4, z, x, -y)
    } else {
        (5, -z, -x, -y)
    };
    let place = |value: f32| {
        if major == 0.0 {
            0.5
        } else {
            (value / major + 1.0) / 2.0
        }
    };
    (face, place(u), place(v))
}

/// Returns red, green, blue, and alpha as bytes. A byte of an integer format is the value itself.
fn color(content: Content, numbers: Numbers, at: [usize; 3], size: usize) -> [u8; 4] {
    let is_integer = matches!(numbers, Numbers::Int | Numbers::Uint);
    match content {
        Content::Zero => [0; 4],
        Content::One => [if is_integer { 1 } else { 255 }; 4],
        Content::Gradient => {
            let scale = if is_integer { 1.0 } else { 255.0 };
            let part = |coordinate: usize| match size {
                1 => 0,
                _ => (coordinate as f32 / (size - 1) as f32 * scale) as u8,
            };
            [part(at[0]), part(at[1]), part(at[2]), scale as u8]
        }
        Content::Chessboard => {
            let is_light = at
                .iter()
                .fold(false, |light, &axis| light ^ (axis < size / 2));
            match (is_light, is_integer) {
                (true, false) => [255; 4],
                (false, false) => [0x80, 0x80, 0x80, 0xff],
                (true, true) => [1; 4],
                (false, true) => [0; 4],
            }
        }
    }
}

fn encode(bytes: &mut Vec<u8>, format: Format, value: u8) {
    match (format.numbers, format.width) {
        (Numbers::Float, 2) => {
            bytes.extend_from_slice(&half_bits(value as f32 / 255.0).to_le_bytes());
        }
        (Numbers::Float, _) => bytes.extend_from_slice(&(value as f32 / 255.0).to_le_bytes()),
        (_, width) => bytes.extend_from_slice(&(value as u64).to_le_bytes()[..width]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texture(format: &str, dimension: usize, size: usize, content: Content) -> Texture {
        Texture {
            dimension,
            is_cube: false,
            is_writable: false,
            is_depth: false,
            array_length: 0,
            size,
            mip_count: 0,
            sample_count: 1,
            format: format.into(),
            content,
        }
    }

    fn floats(bytes: &[u8]) -> Vec<f32> {
        bytes
            .chunks(4)
            .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
            .collect()
    }

    #[test]
    fn reads_format_names() {
        let half = format("RGBA16Float").unwrap();
        assert_eq!(
            (half.channels, half.width, half.numbers),
            (4, 2, Numbers::Float)
        );
        assert_eq!(format("D32Float").unwrap().channels, 1);
        assert_eq!(format("R_Float32"), None);
        assert_eq!(format("RGBA8Float"), None);
    }

    #[test]
    fn builds_every_mip_level_and_layer() {
        let image = Image::new(&texture("RGBA8Unorm", 2, 4, Content::One)).unwrap();
        assert_eq!((image.mips, image.bytes.len()), (3, (16 + 4 + 1) * 4));
        assert_eq!(image.offset([1, 2, 0], 0, 0), Some(9 * 4));
        assert_eq!(image.offset([0, 0, 0], 0, 1), Some(16 * 4));
        assert_eq!(image.offset([4, 0, 0], 0, 0), None);
        assert_eq!(floats(&image.load(Some(0))), [1.0; 4]);
        assert_eq!(floats(&image.load(None)), [0.0; 4]);
    }

    #[test]
    fn draws_gradients_and_chessboards() {
        let image = Image::new(&texture("RG32Float", 2, 4, Content::Gradient)).unwrap();
        let texel = floats(&image.load(image.offset([3, 1, 0], 0, 0)));
        assert_eq!(texel, [1.0, 85.0 / 255.0, 0.0, 1.0]);
        let image = Image::new(&texture("R32Uint", 1, 4, Content::Chessboard)).unwrap();
        assert_eq!(image.load(image.offset([1, 0, 0], 0, 0))[..4], [1, 0, 0, 0]);
        assert_eq!(image.load(image.offset([2, 0, 0], 0, 0))[..4], [0, 0, 0, 0]);
    }

    #[test]
    fn samples_the_nearest_texel() {
        let image = Image::new(&texture("R32Float", 1, 4, Content::Gradient)).unwrap();
        assert_eq!(
            image.sample_offset(&[0.5], 0.0),
            image.offset([2, 0, 0], 0, 0)
        );
        assert_eq!(
            image.sample_offset(&[1.0], 9.0),
            image.offset([0, 0, 0], 0, 2)
        );
        assert_eq!(cube_face([0.0, -1.0, 0.0]), (3, 0.5, 0.5));
    }
}
