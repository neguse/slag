//! The values that a shader exchanges with its neighbours, and their places in registers.

use super::emit::Emitter;
use super::ir::MdId;
use super::resource::component;
use slag_base::{List, Text, list};
use slag_ir::{Interp, Scalar, System};

/// The numbers that DXIL has for the meanings of elements.
pub fn kind(s: Option<System>) -> u8 {
    match s {
        Some(System::VertexId) => 1,
        Some(System::InstanceId) => 2,
        Some(System::Position) => 3,
        Some(System::RenderTargetArrayIndex) => 4,
        Some(System::ViewportArrayIndex) => 5,
        Some(System::ClipDistance) => 6,
        Some(System::CullDistance) => 7,
        Some(System::PrimitiveId) => 10,
        Some(System::SampleIndex) => 12,
        Some(System::IsFrontFace) => 13,
        Some(System::Coverage) => 14,
        Some(System::Target) => 16,
        Some(System::Depth) => 17,
        Some(System::DepthLessEqual) => 18,
        Some(System::DepthGreaterEqual) => 19,
        Some(System::StencilRef) => 20,
        Some(System::Barycentrics) => 28,
        Some(System::ShadingRate) => 29,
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
    pub cols: u8,
    pub mode: u8,
    /// The first register and component, which are not known before all elements are.
    pub row: Option<u32>,
    pub col: u8,
    /// The components that the code reads or writes.
    pub used: u8,
}

#[derive(Default, Debug)]
pub struct Signature {
    pub elements: List<Element>,
    /// Registers that are taken.
    pub rows: u32,
}

const ROWS: usize = 32;
const TAKEN: u8 = 1;
const FREE: u8 = 2;
const SYSTEM: u8 = 4;
const GENERATED: u8 = 8;
const DISTANCE: u8 = 16;

/// What one register holds.
#[derive(Clone, Copy, Default)]
struct Register {
    mode: u8,
    wide: Option<bool>,
    /// For each component whether it is taken, and which elements cannot go there.
    flags: [u8; 4],
}

fn flag(p: Placing) -> u8 {
    match p {
        Placing::System => SYSTEM,
        Placing::Generated => GENERATED,
        Placing::Distance => DISTANCE,
        _ => FREE,
    }
}

impl Register {
    /// Whether the element can be at the column.
    fn takes(&self, e: &Element, col: usize) -> bool {
        let flag = flag(e.placing);
        let shares = self.flags.iter().any(|f| f & TAKEN != 0);
        if shares && (self.mode != e.mode || self.wide != Some(e.scalar.bits() == 16)) {
            return false;
        }
        self.flags[col..col + e.cols as usize]
            .iter()
            .all(|f| f & (TAKEN | flag) == 0)
    }
    fn put(&mut self, e: &Element, col: usize) {
        self.mode = e.mode;
        self.wide = Some(e.scalar.bits() == 16);
        let own = flag(e.placing);
        // From left to right, a register has values of the program, then those of the hardware, then what it makes.
        let (left, right) = match own {
            FREE => (SYSTEM | GENERATED | DISTANCE, 0),
            GENERATED => (0, FREE | SYSTEM | DISTANCE),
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

impl Signature {
    /// Gives every element its place. Tells whether there was room.
    ///
    /// A pixel shader may take only the first elements of what the vertex shader gives.
    /// So the elements are placed in their order, and none depends on what comes after it.
    pub fn place(&mut self, is_assembled: bool) -> bool {
        let mut registers = [Register::default(); ROWS];
        // The distances are placed among themselves first, in up to two registers that are theirs alone.
        let mut distances = [Register::default(); 2];
        let mut own: [Option<u32>; 2] = [None; 2];
        let mut fits = true;
        for e in self.elements.iter_mut() {
            let place = match e.placing {
                Placing::None => continue,
                Placing::Target => Some((e.index as usize, 0)),
                // What comes from vertex buffers has a register of its own.
                _ if is_assembled => Some((self.rows as usize, 0)),
                Placing::Distance => {
                    let Some((n, col)) = find(&distances, e) else {
                        fits = false;
                        continue;
                    };
                    distances[n].put(e, col);
                    let row = match own[n] {
                        Some(r) => r as usize,
                        None => {
                            let whole = Element {
                                cols: 4,
                                ..e.clone()
                            };
                            let Some((r, _)) = find(&registers, &whole) else {
                                fits = false;
                                continue;
                            };
                            registers[r].put(&whole, 0);
                            own[n] = Some(r as u32);
                            r
                        }
                    };
                    Some((row, col))
                }
                _ => {
                    let p = find(&registers, e);
                    if let Some((r, col)) = p {
                        registers[r].put(e, col);
                    }
                    p
                }
            };
            let Some((row, col)) = place.filter(|p| p.0 < ROWS) else {
                fits = false;
                continue;
            };
            e.row = Some(row as u32);
            e.col = col as u8;
            self.rows = self.rows.max(row as u32 + 1);
        }
        fits
    }
}

/// The first place where an element can be.
fn find(registers: &[Register], e: &Element) -> Option<(usize, usize)> {
    registers.iter().enumerate().find_map(|(row, r)| {
        let col = (0..=4 - e.cols as usize).find(|&c| r.takes(e, c))?;
        Some((row, col))
    })
}

impl Emitter<'_> {
    /// The node with all elements, or none if there are none.
    pub fn signature_metadata(&mut self, output: bool) -> Option<MdId> {
        let s = if output { &self.outputs } else { &self.inputs };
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
    fn element_node(&mut self, id: u32, e: &Element) -> MdId {
        const USED: u32 = 3;
        let index = self.out.md_int(32, e.index);
        let indices = self.out.md_node(list![Some(index)]);
        // Without a register, both numbers are minus one.
        let (row, col) = match e.row {
            Some(r) => (r, e.col as u32),
            None => (u32::MAX, u8::MAX as u32),
        };
        let more = if e.used == 0 {
            None
        } else {
            let (tag, used) = (
                self.out.md_int(32, USED),
                self.out.md_int(32, e.used as u32),
            );
            Some(self.out.md_node(list![Some(tag), Some(used)]))
        };
        let items = list![
            Some(self.out.md_int(32, id)),
            Some(self.out.md_text(&e.name)),
            Some(self.out.md_int(8, component(e.scalar))),
            Some(self.out.md_int(8, e.kind as u32)),
            Some(indices),
            Some(self.out.md_int(8, e.mode as u32)),
            Some(self.out.md_int(32, 1)),
            Some(self.out.md_int(8, e.cols as u32)),
            Some(self.out.md_int(32, row)),
            Some(self.out.md_int(8, col)),
            more,
        ];
        self.out.md_node(items)
    }
}
