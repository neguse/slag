//! The values that a shader exchanges with its neighbours, and their places in registers.

use super::emit::Emitter;
use super::ir::MdId;
use super::resource::component;
use slag_base::{List, Text, list, text};
use slag_ir::{Interp, Scalar, System};

/// Some of the meanings, which code asks for.
pub mod meaning {
    pub const POSITION: u8 = 3;
    pub const SAMPLE_INDEX: u8 = 12;
    pub const DEPTH: u8 = 17;
    pub const BARYCENTRICS: u8 = 28;
    pub const DEPTH_LESS_EQUAL: u8 = 18;
    pub const DEPTH_GREATER_EQUAL: u8 = 19;
    pub const TESS_FACTOR: u8 = 25;
    pub const INSIDE_TESS_FACTOR: u8 = 26;
}

/// The lists of values that a shader has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Input,
    Output,
    /// What exists once for a patch, or for a primitive of a mesh.
    Patch,
}

/// The numbers that DXIL has for the meanings of elements.
pub fn kind(s: Option<System>) -> u8 {
    match s {
        Some(System::VertexId) => 1,
        Some(System::InstanceId) => 2,
        Some(System::Position) => meaning::POSITION,
        Some(System::RenderTargetArrayIndex) => 4,
        Some(System::ViewportArrayIndex) => 5,
        Some(System::ClipDistance) => 6,
        Some(System::CullDistance) => 7,
        Some(System::PrimitiveId) => 10,
        Some(System::SampleIndex) => meaning::SAMPLE_INDEX,
        Some(System::IsFrontFace) => 13,
        Some(System::Coverage) => 14,
        Some(System::Target) => 16,
        Some(System::Depth) => meaning::DEPTH,
        Some(System::DepthLessEqual) => meaning::DEPTH_LESS_EQUAL,
        Some(System::DepthGreaterEqual) => meaning::DEPTH_GREATER_EQUAL,
        Some(System::StencilRef) => 20,
        Some(System::TessFactor) => meaning::TESS_FACTOR,
        Some(System::InsideTessFactor) => meaning::INSIDE_TESS_FACTOR,
        Some(System::Barycentrics) => 28,
        Some(System::ShadingRate) => 29,
        Some(System::CullPrimitive) => 30,
        // Everything else is a value like any other.
        _ => 0,
    }
}

/// How the hardware computes a value between the corners of a triangle.
pub mod mode {
    pub const UNDEFINED: u8 = 0;
    pub const CONSTANT: u8 = 1;
    pub const LINEAR: u8 = 2;
    pub const LINEAR_CENTROID: u8 = 3;
    pub const NO_PERSPECTIVE: u8 = 4;
    pub const NO_PERSPECTIVE_CENTROID: u8 = 5;
    pub const LINEAR_SAMPLE: u8 = 6;
    pub const NO_PERSPECTIVE_SAMPLE: u8 = 7;
}

pub fn interpolation(i: Interp, s: Scalar, system: Option<System>) -> u8 {
    if !s.is_float() || i.flat || i.per_vertex {
        return mode::CONSTANT;
    }
    // The position on the screen has no perspective any more.
    let flat_screen = i.no_perspective || system == Some(System::Position);
    match (flat_screen, i.centroid, i.sample) {
        (false, false, false) => mode::LINEAR,
        (false, _, true) => mode::LINEAR_SAMPLE,
        (false, true, _) => mode::LINEAR_CENTROID,
        (true, false, false) => mode::NO_PERSPECTIVE,
        (true, _, true) => mode::NO_PERSPECTIVE_SAMPLE,
        (true, true, _) => mode::NO_PERSPECTIVE_CENTROID,
    }
}

/// How an element gets its register.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Placing {
    /// Values of the program.
    Free,
    /// Values that the hardware uses.
    System,
    /// Values that the hardware makes.
    Generated,
    /// Clip and cull distances, which share two registers.
    Distance,
    /// The factors of tessellation. Several of them stand in the last column.
    Factor,
    /// The register is the number of the render target.
    Target,
    /// It has no register.
    None,
}

#[derive(Clone, Debug)]
pub struct Element {
    /// The semantic without its number.
    pub name: Text,
    pub index: u32,
    pub kind: u8,
    pub placing: Placing,
    /// The numbers as the hardware has them.
    pub scalar: Scalar,
    /// An array or a matrix takes one register after the other, all at the same components.
    pub rows: u32,
    pub cols: u8,
    pub mode: u8,
    /// The first register and component, which are not known before all elements are.
    pub row: Option<u32>,
    pub col: u8,
    /// The components that the code reads or writes.
    pub used: u8,
    /// The components of which the code chooses the row while it runs.
    pub chosen: u8,
    /// Which stream of a geometry shader has it.
    pub stream: u8,
}

impl Element {
    /// The semantic, as programs write it.
    pub fn title(&self) -> Text {
        match self.index {
            // This is the same as no number.
            0 => self.name.clone(),
            n => text!("{}{n}", self.name),
        }
    }
    /// How many numbers it has. An array in the source can be longer than any register file, which is reported later.
    pub fn numbers(&self) -> u32 {
        self.rows.saturating_mul(self.cols as u32)
    }
}

/// The streams that a geometry shader can have.
pub const STREAMS: usize = 4;

#[derive(Default, Debug)]
pub struct Signature {
    pub elements: List<Element>,
    /// Registers that are taken, in each stream.
    pub rows: [u32; STREAMS],
}

const ROWS: usize = 32;
const TAKEN: u8 = 1;
const FREE: u8 = 2;
const SYSTEM: u8 = 4;
const GENERATED: u8 = 8;
const DISTANCE: u8 = 16;
const FACTOR: u8 = 32;

/// The column in which several factors of tessellation stand.
const LAST: usize = 3;

/// What one register holds.
#[derive(Clone, Copy, Default)]
struct Register {
    mode: u8,
    wide: Option<bool>,
    /// Whether some element goes on in the register before or after this one, and whether that is settled.
    ///
    /// The hardware indexes whole registers, so everything beside an array has to allow it.
    goes_on: u8,
    settled: bool,
    /// For each component whether it is taken, and which elements cannot go there.
    flags: [u8; 4],
}

fn flag(p: Placing) -> u8 {
    match p {
        Placing::System => SYSTEM,
        Placing::Generated => GENERATED,
        Placing::Distance => DISTANCE,
        Placing::Factor => FACTOR,
        _ => FREE,
    }
}

/// Whether an element with some rows goes on before and after one of them.
fn neighbours(row: usize, rows: u32) -> u8 {
    const BEFORE: u8 = 1;
    const AFTER: u8 = 2;
    let after = row + 1 < rows as usize;
    (if row > 0 { BEFORE } else { 0 }) | if after { AFTER } else { 0 }
}

impl Register {
    /// Whether the row of the element can be at the column.
    fn takes(&self, e: &Element, row: usize, col: usize) -> bool {
        let flag = flag(e.placing);
        let next = neighbours(row, e.rows);
        let all = self.goes_on | next;
        let alone = matches!(flag, SYSTEM | GENERATED);
        if self.goes_on != 0 && alone
            || self.settled && all != self.goes_on
            || flag == FACTOR && all != next
        {
            return false;
        }
        let shares = self.flags.iter().any(|f| f & TAKEN != 0);
        if shares && (self.mode != e.mode || self.wide != Some(e.scalar.bits() == 16)) {
            return false;
        }
        self.flags[col..col + e.cols as usize]
            .iter()
            .all(|f| f & (TAKEN | flag) == 0)
    }
    fn put(&mut self, e: &Element, row: usize, col: usize) {
        self.mode = e.mode;
        self.wide = Some(e.scalar.bits() == 16);
        let own = flag(e.placing);
        self.goes_on |= neighbours(row, e.rows);
        self.settled |= matches!(own, SYSTEM | GENERATED | FACTOR);
        // From left to right, a register has values of the program, then those of the hardware, then what it makes.
        let (left, right) = match own {
            FREE => (SYSTEM | GENERATED | DISTANCE | FACTOR, 0),
            GENERATED => (0, FREE | SYSTEM | DISTANCE | FACTOR),
            _ => (GENERATED, FREE),
        };
        for (k, f) in self.flags.iter_mut().enumerate() {
            if *f & TAKEN != 0 {
                continue;
            }
            if k < col {
                *f |= left;
            } else if k < col + e.cols as usize {
                *f = TAKEN | own;
            } else {
                *f |= right;
            }
        }
    }
}

/// The registers that hold distances to planes. The hardware has two of them.
#[derive(Default)]
struct Distances {
    inside: [Register; 2],
    /// Which registers they are among all.
    rows: [Option<u32>; 2],
}

impl Distances {
    /// Finds a place for an element, and takes registers for it if those that there are have no room.
    fn put(&mut self, e: &Element, registers: &mut [Register]) -> Option<(usize, usize)> {
        let (at, col) = find(&self.inside, e)?;
        let whole = |rows| Element {
            rows,
            cols: 4,
            ..e.clone()
        };
        let mut take = |from: usize, to: usize, rows: u32| {
            let e = whole(rows);
            let (row, _) = find(&registers[from..to], &e)?;
            put(registers, &e, from + row, 0);
            Some((from + row) as u32)
        };
        if e.rows == 1 {
            if self.rows[at].is_none() {
                self.rows[at] = Some(take(0, ROWS, 1)?);
            }
        } else {
            // The rows of one element follow each other, so the two registers have to.
            match self.rows {
                [None, _] => {
                    let row = take(0, ROWS, 2)?;
                    self.rows = [Some(row), Some(row + 1)];
                }
                [Some(a), None] => {
                    let next = a as usize + 1;
                    self.rows[1] = Some(take(next, (next + 1).min(ROWS), 1)?);
                }
                [Some(a), Some(b)] if a + 1 != b => return None,
                _ => {}
            }
        }
        put(&mut self.inside, e, at, col);
        Some((self.rows[at]? as usize, col))
    }
}

/// What finds no register, and how to need fewer of them.
pub type Excess = (&'static str, &'static str);

/// How to need fewer registers.
pub const FEWER: &str = "pass fewer values, or put several numbers into one vector";

impl Signature {
    /// The numbers of all elements together.
    pub fn numbers(&self) -> u32 {
        let numbers = self.elements.iter().map(Element::numbers);
        numbers.fold(0, u32::saturating_add)
    }
    pub fn has(&self, meanings: &[u8]) -> bool {
        self.elements.iter().any(|e| meanings.contains(&e.kind))
    }
    /// Whether a fragment shader with these inputs runs for each sample of a pixel.
    pub fn runs_by_sample(&self) -> bool {
        let mut all = self.elements.iter();
        self.has(&[meaning::SAMPLE_INDEX])
            || all.any(|e| matches!(e.mode, mode::LINEAR_SAMPLE | mode::NO_PERSPECTIVE_SAMPLE))
    }
    /// Gives every element its place, or tells what there is too much of and what to do about it.
    ///
    /// A pixel shader may take only the first elements of what the vertex shader gives.
    /// So the elements are placed in their order, and none depends on what comes after it.
    pub fn place(&mut self, is_assembled: bool) -> Result<(), Excess> {
        (0..STREAMS as u8).try_for_each(|n| self.place_stream(n, is_assembled))
    }
    fn place_stream(&mut self, stream: u8, is_assembled: bool) -> Result<(), Excess> {
        let mut registers = [Register::default(); ROWS];
        // The distances are placed among themselves first, in up to two registers that are theirs alone.
        let mut distances = Distances::default();
        let rows = &mut self.rows[stream as usize];
        for e in self.elements.iter_mut().filter(|e| e.stream == stream) {
            let place = match e.placing {
                Placing::None => continue,
                Placing::Target => Some((e.index as usize, 0)),
                // What comes from vertex buffers has a register of its own.
                _ if is_assembled => Some((*rows as usize, 0)),
                Placing::Distance => distances.put(e, &mut registers),
                _ => {
                    let p = find(&registers, e);
                    if let Some((r, col)) = p {
                        put(&mut registers, e, r, col);
                    }
                    p
                }
            };
            let end = |row: usize| row + e.rows as usize;
            let Some((row, col)) = place.filter(|p| end(p.0) <= ROWS) else {
                return Err(match e.placing {
                    Placing::Distance => (
                        "more clip and cull distances than two registers can hold",
                        "leave out some of the planes, or discard pixels in the fragment shader",
                    ),
                    _ => (
                        "more values between two stages than 32 registers can hold",
                        FEWER,
                    ),
                });
            };
            e.row = Some(row as u32);
            e.col = col as u8;
            *rows = (*rows).max(row as u32 + e.rows);
        }
        Ok(())
    }
}

/// The first place where an element can be.
fn find(registers: &[Register], e: &Element) -> Option<(usize, usize)> {
    let mut windows = registers.windows(e.rows as usize).enumerate();
    let first = match e.placing {
        Placing::Factor if e.rows > 1 => LAST,
        _ => 0,
    };
    windows.find_map(|(row, part)| {
        let mut cols = first..=4 - e.cols as usize;
        let part = part.iter().enumerate();
        let col = cols.find(|&c| part.clone().all(|(k, r)| r.takes(e, k, c)))?;
        Some((row, col))
    })
}

fn put(registers: &mut [Register], e: &Element, row: usize, col: usize) {
    let own = registers.iter_mut().skip(row).take(e.rows as usize);
    for (k, r) in own.enumerate() {
        r.put(e, k, col);
    }
}

impl Emitter<'_> {
    /// The node with all elements, or none if there are none.
    pub fn signature_metadata(&mut self, side: Side) -> Option<MdId> {
        let s = self.side(side);
        if s.elements.is_empty() {
            return None;
        }
        let elements = s.elements.clone();
        let nodes = elements
            .iter()
            .enumerate()
            .map(|(n, e)| Some(self.element_node(n as u32, e)))
            .collect();
        Some(self.out.md_node(nodes))
    }
    pub fn side(&self, side: Side) -> &Signature {
        match side {
            Side::Input => &self.inputs,
            Side::Output => &self.outputs,
            Side::Patch => &self.patch,
        }
    }
    pub fn side_mut(&mut self, side: Side) -> &mut Signature {
        match side {
            Side::Input => &mut self.inputs,
            Side::Output => &mut self.outputs,
            Side::Patch => &mut self.patch,
        }
    }
    fn element_node(&mut self, id: u32, e: &Element) -> MdId {
        const STREAM: u32 = 0;
        const CHOSEN: u32 = 2;
        const USED: u32 = 3;
        let indices = (0..e.rows)
            .map(|k| Some(self.out.md_int(32, e.index.wrapping_add(k))))
            .collect();
        let indices = self.out.md_node(indices);
        // Without a register, both numbers are minus one.
        let (row, col) = match e.row {
            Some(r) => (r, e.col as u32),
            None => (u32::MAX, u8::MAX as u32),
        };
        let mut more = List::new();
        for (tag, n) in [(STREAM, e.stream), (CHOSEN, e.chosen), (USED, e.used)] {
            if n != 0 {
                more.extend([tag, n as u32].map(|n| Some(self.out.md_int(32, n))));
            }
        }
        let more = match more.is_empty() {
            true => None,
            false => Some(self.out.md_node(more)),
        };
        let items = list![
            Some(self.out.md_int(32, id)),
            Some(self.out.md_text(&e.name)),
            Some(self.out.md_int(8, component(e.scalar))),
            Some(self.out.md_int(8, e.kind as u32)),
            Some(indices),
            Some(self.out.md_int(8, e.mode as u32)),
            Some(self.out.md_int(32, e.rows)),
            Some(self.out.md_int(8, e.cols as u32)),
            Some(self.out.md_int(32, row)),
            Some(self.out.md_int(8, col)),
            more,
        ];
        self.out.md_node(items)
    }
}
