//! Runs a kernel that upstream compiled into a shared library.
//!
//! The runner starts its own program again for this, so that a kernel that crashes takes down only that process.
//! The kernel file is text, one item on each line:
//!
//! ```text
//! library <path>
//! entry <name>
//! dispatch <x> <y> <z>
//! block <hexadecimal bytes, or ->
//! link <block> <offset> block <target block>
//! link <block> <offset> texture <dimension> <cube> <writable> <array length> <size> <mips> <format> <content>
//! dump <block> <bytes>
//! ```
//!
//! After the run, the program prints [`MARKER`] and then the bytes of each dump on a line of its own.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::fmt::Write;

use crate::bind::{GLOBALS, Link, Memory, PARAMETERS, Target};
use crate::test_input::{Content, Texture};
use crate::texture::Image;

/// Separates the text that the kernel prints from the dumps.
pub const MARKER: &str = "slag-conformance dumps";

pub struct Kernel {
    pub library: String,
    pub entry: String,
    pub dispatch: [u32; 3],
    pub memory: Memory,
}

const CONTENTS: [(Content, &str); 4] = [
    (Content::Zero, "zero"),
    (Content::One, "one"),
    (Content::Chessboard, "chessboard"),
    (Content::Gradient, "gradient"),
];

impl Kernel {
    pub fn print(&self) -> String {
        let [x, y, z] = self.dispatch;
        let mut text = format!(
            "library {}\nentry {}\ndispatch {x} {y} {z}\n",
            self.library, self.entry
        );
        for block in &self.memory.blocks {
            let _ = writeln!(text, "block {}", print_bytes(block));
        }
        for Link {
            block,
            offset,
            target,
        } in &self.memory.links
        {
            let _ = match target {
                Target::Block(target) => writeln!(text, "link {block} {offset} block {target}"),
                // The binder makes these for a GPU only.
                Target::Texels(..)
                | Target::Elements { .. }
                | Target::Sampler(_)
                | Target::Scene => Ok(()),
                Target::Texture(texture) => {
                    let content = CONTENTS
                        .iter()
                        .find(|(content, _)| *content == texture.content);
                    writeln!(
                        text,
                        "link {block} {offset} texture {} {} {} {} {} {} {} {}",
                        texture.dimension,
                        texture.is_cube as u8,
                        texture.is_writable as u8,
                        texture.array_length,
                        texture.size,
                        texture.mip_count,
                        texture.format,
                        content.map_or("one", |(_, name)| name)
                    )
                }
            };
        }
        for dump in &self.memory.dumps {
            let _ = writeln!(text, "dump {} {}", dump.block, dump.bytes);
        }
        text
    }

    pub fn parse(text: &str) -> Option<Self> {
        let mut kernel = Kernel {
            library: String::new(),
            entry: String::new(),
            dispatch: [1; 3],
            memory: Memory::default(),
        };
        for line in text.lines() {
            let (item, rest) = line.split_once(' ')?;
            let words: Vec<&str> = rest.split(' ').collect();
            let number = |index: usize| words.get(index)?.parse::<usize>().ok();
            match item {
                "library" => kernel.library = rest.to_string(),
                "entry" => kernel.entry = rest.to_string(),
                "dispatch" => {
                    kernel.dispatch = [number(0)? as u32, number(1)? as u32, number(2)? as u32];
                }
                "block" => kernel.memory.blocks.push(parse_bytes(rest)?),
                "dump" => kernel.memory.dumps.push(crate::bind::Dump {
                    block: number(0)?,
                    bytes: number(1)?,
                    scalar: None,
                }),
                "link" => {
                    let target = match *words.get(2)? {
                        "block" => Target::Block(number(3)?),
                        _ => Target::Texture(Texture {
                            dimension: number(3)?,
                            is_cube: number(4)? == 1,
                            is_writable: number(5)? == 1,
                            is_depth: false,
                            array_length: number(6)?,
                            size: number(7)?,
                            mip_count: number(8)?,
                            sample_count: 1,
                            format: words.get(9)?.to_string(),
                            content: CONTENTS
                                .iter()
                                .find(|(_, name)| Some(name) == words.get(10))?
                                .0,
                        }),
                    };
                    let (block, offset) = (number(0)?, number(1)?);
                    kernel.memory.links.push(Link {
                        block,
                        offset,
                        target,
                    });
                }
                _ => return None,
            }
        }
        Some(kernel)
    }
}

fn print_bytes(bytes: &[u8]) -> String {
    match bytes.is_empty() {
        true => "-".into(),
        false => bytes.iter().map(|byte| format!("{byte:02x}")).collect(),
    }
}

fn parse_bytes(text: &str) -> Option<Vec<u8>> {
    if text == "-" {
        return Some(Vec::new());
    }
    let pair = |at: usize| u8::from_str_radix(text.get(at..at + 2)?, 16).ok();
    (0..text.len()).step_by(2).map(pair).collect()
}

/// Splits the output of the host process into the text of the kernel and the words of each dump.
pub fn parse_dumps(output: &str) -> Option<(String, Vec<Vec<u32>>)> {
    let (text, dumps) = output.rsplit_once(MARKER)?;
    let words = |line: &str| {
        let bytes = parse_bytes(line)?;
        let word = |chunk: &[u8]| {
            let mut word = [0; 4];
            word[..chunk.len()].copy_from_slice(chunk);
            u32::from_le_bytes(word)
        };
        Some(bytes.chunks(4).map(word).collect())
    };
    let dumps: Option<_> = dumps.trim().lines().map(words).collect();
    Some((text.to_string(), dumps?))
}

unsafe extern "C" {
    fn fflush(stream: *mut c_void) -> c_int;
}

/// What the system has for libraries that a program loads while it runs.
#[cfg(unix)]
mod system {
    use super::*;

    unsafe extern "C" {
        fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
        fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
        fn dlerror() -> *const c_char;
    }

    pub fn load(path: &CStr) -> Result<*mut c_void, String> {
        const RTLD_NOW: c_int = 2;
        // SAFETY: the path is a valid C string, and so is the text of an error.
        unsafe {
            let library = dlopen(path.as_ptr(), RTLD_NOW);
            match library.is_null() {
                true => Err(CStr::from_ptr(dlerror()).to_string_lossy().into_owned()),
                false => Ok(library),
            }
        }
    }

    /// The address of a function, or null.
    ///
    /// # Safety
    /// The library must come from [`load`].
    pub unsafe fn function(library: *mut c_void, name: &CStr) -> *mut c_void {
        // SAFETY: the name is a valid C string.
        unsafe { dlsym(library, name.as_ptr()) }
    }
}

#[cfg(windows)]
mod system {
    use super::*;

    unsafe extern "system" {
        fn LoadLibraryA(path: *const c_char) -> *mut c_void;
        fn GetProcAddress(library: *mut c_void, name: *const c_char) -> *mut c_void;
    }

    pub fn load(path: &CStr) -> Result<*mut c_void, String> {
        // SAFETY: the path is a valid C string.
        let library = unsafe { LoadLibraryA(path.as_ptr()) };
        match library.is_null() {
            true => Err(std::io::Error::last_os_error().to_string()),
            false => Ok(library),
        }
    }

    /// The address of a function, or null.
    ///
    /// # Safety
    /// The library must come from [`load`].
    pub unsafe fn function(library: *mut c_void, name: &CStr) -> *mut c_void {
        // SAFETY: the name is a valid C string.
        unsafe { GetProcAddress(library, name.as_ptr()) }
    }
}

/// `ComputeVaryingInput` of upstream's prelude.
#[repr(C)]
struct Varying {
    start: [u32; 3],
    end: [u32; 3],
}

type Entry = unsafe extern "C" fn(*const Varying, *mut c_void, *mut c_void);

/// Zeroed space after each block, so that a kernel that reads a little too far still gives a stable answer.
const PADDING: usize = 4096;

/// Loads the library, runs the kernel, and prints the dumps.
pub fn run(kernel: &Kernel) -> Result<(), String> {
    let memory = &kernel.memory;
    // The element type gives the alignment that vectors need.
    let mut blocks: Vec<Vec<u128>> = Vec::new();
    for block in &memory.blocks {
        let mut space = vec![0u128; (block.len() + PADDING).div_ceil(16)];
        for (chunk, slot) in block.chunks(16).zip(&mut space) {
            let mut bytes = [0; 16];
            bytes[..chunk.len()].copy_from_slice(chunk);
            *slot = u128::from_le_bytes(bytes);
        }
        blocks.push(space);
    }
    let addresses: Vec<*mut u8> = blocks
        .iter_mut()
        .map(|block| block.as_mut_ptr().cast())
        .collect();
    for link in &memory.links {
        let address = match &link.target {
            Target::Block(target) => *addresses.get(*target).ok_or("a link has no target")?,
            Target::Texture(texture) => TextureObject::leak(texture)?.cast(),
            Target::Texels(..) | Target::Elements { .. } | Target::Sampler(_) | Target::Scene => {
                return Err("a link has a target that the CPU does not know".into());
            }
        };
        let place = *addresses.get(link.block).ok_or("a link has no block")?;
        if link.offset + 8 > memory.blocks[link.block].len() {
            return Err("a link lies outside its block".into());
        }
        // SAFETY: the check above keeps the write inside the block, and nothing else uses it yet.
        unsafe {
            place
                .add(link.offset)
                .cast::<*mut u8>()
                .write_unaligned(address)
        };
    }
    let library = CString::new(kernel.library.as_str()).map_err(|error| error.to_string())?;
    let entry = CString::new(kernel.entry.as_str()).map_err(|error| error.to_string())?;
    let varying = Varying {
        start: [0; 3],
        end: kernel.dispatch,
    };
    let pointer = |block: usize| {
        addresses
            .get(block)
            .map_or(std::ptr::null_mut(), |at| at.cast())
    };
    let library = system::load(&library)?;
    // SAFETY: upstream exports every kernel with the signature `Entry`, and the blocks stay alive until the end of this function.
    // A kernel that breaks memory only harms this process.
    unsafe {
        let symbol = system::function(library, &entry);
        if symbol.is_null() {
            return Err(format!("the library has no kernel `{}`", kernel.entry));
        }
        let function = std::mem::transmute::<*mut c_void, Entry>(symbol);
        function(&varying, pointer(PARAMETERS), pointer(GLOBALS));
        // The kernel prints through the C library, which has a buffer of its own.
        fflush(std::ptr::null_mut());
    }
    println!("{MARKER}");
    for dump in &memory.dumps {
        let address = *addresses.get(dump.block).ok_or("a dump has no block")?;
        if dump.bytes > memory.blocks[dump.block].len() {
            return Err("a dump is larger than its block".into());
        }
        // SAFETY: the block is alive and holds at least this many bytes.
        let bytes = unsafe { std::slice::from_raw_parts(address, dump.bytes) };
        println!("{}", print_bytes(bytes));
    }
    Ok(())
}

/// `TextureDimensions` of upstream's prelude.
#[repr(C)]
struct Dimensions {
    shape: u32,
    width: u32,
    height: u32,
    depth: u32,
    levels: u32,
    layers: u32,
}

/// The virtual functions of `ITexture` and `IRWTexture`, in the order of the C++ declaration.
#[repr(C)]
struct Functions {
    dimensions: unsafe extern "C" fn(*mut TextureObject, c_int) -> Dimensions,
    load: unsafe extern "C" fn(*mut TextureObject, *const i32, *mut u8, usize),
    sample: unsafe extern "C" fn(*mut TextureObject, *mut c_void, *const f32, *mut u8, usize),
    sample_level:
        unsafe extern "C" fn(*mut TextureObject, *mut c_void, *const f32, f32, *mut u8, usize),
    reference: unsafe extern "C" fn(*mut TextureObject, *const u32) -> *mut u8,
}

static FUNCTIONS: Functions = Functions {
    dimensions,
    load,
    sample,
    sample_level,
    reference,
};

/// Looks like a C++ object, which starts with a pointer to its virtual functions.
#[repr(C)]
struct TextureObject {
    functions: &'static Functions,
    image: Image,
    is_array: bool,
    is_writable: bool,
}

impl TextureObject {
    /// Creates an object that lives until the process ends.
    fn leak(texture: &Texture) -> Result<*mut Self, String> {
        Ok(Box::into_raw(Box::new(TextureObject {
            functions: &FUNCTIONS,
            image: Image::new(texture)?,
            is_array: texture.array_length > 0,
            is_writable: texture.is_writable,
        })))
    }

    /// Splits the coordinates of a texel into the position, the layer, and the rest.
    ///
    /// # Safety
    /// `at` must point at as many coordinates as the shape of the texture asks for.
    unsafe fn texel(&self, at: *const i32) -> (Option<[usize; 3]>, usize, usize) {
        let count = self.image.dimension + self.is_array as usize;
        // SAFETY: the caller passes at least this many coordinates.
        let values = unsafe { std::slice::from_raw_parts(at, count) };
        let mut position = Some([0; 3]);
        for (index, &value) in values[..self.image.dimension].iter().enumerate() {
            position = position
                .zip(usize::try_from(value).ok())
                .map(|(mut position, value)| {
                    position[index] = value;
                    position
                });
        }
        let layer = values
            .get(self.image.dimension)
            .map_or(0, |&layer| layer as usize);
        (position, layer, count)
    }
}

unsafe extern "C" fn dimensions(this: *mut TextureObject, mip: c_int) -> Dimensions {
    // SAFETY: the kernel only has pointers that `leak` returned.
    let TextureObject {
        image, is_array, ..
    } = unsafe { &*this };
    let size = (image.size >> mip.max(0)) as u32;
    let faces = if image.is_cube { 6 } else { 1 };
    Dimensions {
        shape: 0,
        width: size,
        height: if image.dimension > 1 { size } else { 0 },
        depth: if image.dimension > 2 { size } else { 0 },
        levels: image.mips as u32,
        layers: if *is_array {
            (image.layers / faces) as u32
        } else {
            0
        },
    }
}

/// Copies the channels that the element type of the shader asks for.
///
/// # Safety
/// `out` must have room for `size` bytes.
unsafe fn store(texel: &[u8], out: *mut u8, size: usize) {
    // SAFETY: the copy stays inside both ranges.
    unsafe { std::ptr::copy_nonoverlapping(texel.as_ptr(), out, size.min(texel.len())) };
}

unsafe extern "C" fn load(this: *mut TextureObject, at: *const i32, out: *mut u8, size: usize) {
    // SAFETY: the kernel passes a texture, the coordinates of its shape, and room for one element.
    // A texture that is not writable also gets the mip level as its last coordinate.
    unsafe {
        let texture = &*this;
        let (position, layer, count) = texture.texel(at);
        let mip = if texture.is_writable {
            0
        } else {
            *at.add(count) as usize
        };
        let offset = position.and_then(|position| texture.image.offset(position, layer, mip));
        store(&texture.image.load(offset), out, size);
    }
}

unsafe extern "C" fn sample(
    this: *mut TextureObject,
    sampler: *mut c_void,
    at: *const f32,
    out: *mut u8,
    size: usize,
) {
    // SAFETY: the arguments are those of `sample_level`.
    unsafe { sample_level(this, sampler, at, 0.0, out, size) };
}

unsafe extern "C" fn sample_level(
    this: *mut TextureObject,
    _sampler: *mut c_void,
    at: *const f32,
    level: f32,
    out: *mut u8,
    size: usize,
) {
    // SAFETY: the kernel passes a texture, the coordinates of its shape, and room for one element.
    unsafe {
        let texture = &*this;
        let axes = if texture.image.is_cube {
            3
        } else {
            texture.image.dimension
        };
        let location = std::slice::from_raw_parts(at, axes + texture.is_array as usize);
        store(
            &texture
                .image
                .load(texture.image.sample_offset(location, level)),
            out,
            size,
        );
    }
}

unsafe extern "C" fn reference(this: *mut TextureObject, at: *const u32) -> *mut u8 {
    // SAFETY: the kernel passes a texture and the coordinates of its shape, and it runs on one thread.
    unsafe {
        let (position, layer, _) = (*this).texel(at.cast());
        let image = &mut (*this).image;
        // A write outside the texture must go somewhere, and the last texel is as good as any.
        let last = image.bytes.len() - image.texel_size();
        let offset = position
            .and_then(|position| image.offset(position, layer, 0))
            .unwrap_or(last);
        image.bytes.as_mut_ptr().add(offset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prints_and_reads_kernels() {
        let text = "library /a b.dylib\nentry main\ndispatch 1 2 3\nblock 00ff\nblock -\nlink 0 8 block 1\nlink 1 0 texture 2 0 1 0 4 1 R32Float gradient\ndump 0 2\n";
        let kernel = Kernel::parse(text).unwrap();
        assert_eq!(kernel.dispatch, [1, 2, 3]);
        assert_eq!(kernel.memory.blocks, [vec![0, 255], vec![]]);
        assert_eq!(kernel.print(), text);
    }

    #[test]
    fn reads_dumps_behind_the_text_of_the_kernel() {
        let output = format!("hello\n{MARKER}\n01000000ff\n-\n");
        let dumps = vec![vec![1, 255], vec![]];
        assert_eq!(parse_dumps(&output), Some(("hello\n".into(), dumps)));
        assert_eq!(parse_dumps("hello"), None);
    }

    #[test]
    fn answers_the_calls_of_a_kernel() {
        let texture = Texture {
            dimension: 2,
            is_cube: false,
            is_writable: true,
            is_depth: false,
            array_length: 0,
            size: 4,
            mip_count: 1,
            sample_count: 1,
            format: "R32Float".into(),
            content: Content::One,
        };
        let object = TextureObject::leak(&texture).unwrap();
        // SAFETY: the object is alive, and each call passes the coordinates of a 2D texture.
        unsafe {
            let size = dimensions(object, -1);
            assert_eq!((size.width, size.height, size.levels), (4, 4, 1));
            reference(object, [1, 2].as_ptr())
                .cast::<f32>()
                .write_unaligned(7.0);
            let mut out = 0f32;
            load(object, [1, 2].as_ptr(), (&raw mut out).cast(), 4);
            assert_eq!(out, 7.0);
            load(object, [-1, 2].as_ptr(), (&raw mut out).cast(), 4);
            assert_eq!(out, 0.0);
            sample(
                object,
                std::ptr::null_mut(),
                [0.0, 0.0].as_ptr(),
                (&raw mut out).cast(),
                4,
            );
            assert_eq!(out, 1.0);
        }
    }
}
