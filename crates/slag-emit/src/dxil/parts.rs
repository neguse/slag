//! The parts of the container that tell the runtime about the program without a look at its code.

use super::algebra::run;
use super::depend::{Dependencies, Reach};
use super::emit::Emitter;
use super::ir::FnId;
use super::resource::{Class, Detail, Record};
use super::signature::{Element, Side, Signature, meaning};
use slag_base::{List, Text, list};
use slag_ir::{Domain, Scalar, Stage};

pub fn word(out: &mut List<u8>, n: u32) {
    out.extend_from_slice(&n.to_le_bytes());
}

fn align(out: &mut List<u8>) {
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
}

/// The numbers that these parts have for the types of components.
fn number(s: Scalar) -> u8 {
    match s {
        Scalar::Bool | Scalar::U32 | Scalar::U8 | Scalar::I8 => 1,
        Scalar::I32 => 2,
        Scalar::F32 => 3,
        Scalar::U16 => 4,
        Scalar::I16 => 5,
        Scalar::F16 => 6,
        Scalar::U64 => 7,
        Scalar::I64 => 8,
        Scalar::F64 => 9,
        // No type of Direct3D.
        Scalar::E4M3 | Scalar::E5M2 | Scalar::BFloat16 => 0,
    }
}

/// The numbers that the signature has for the meanings of elements.
///
/// Those of the factors of tessellation depend on what is divided. The two factors of a line are different things.
fn system_value(kind: u8, domain: Option<Domain>, row: u32) -> u32 {
    match kind {
        meaning::TESS_FACTOR => match domain {
            Some(Domain::Quad) => 11,
            Some(Domain::Isoline) if row > 0 => 15,
            Some(Domain::Isoline) => 16,
            _ => 13,
        },
        meaning::INSIDE_TESS_FACTOR => match domain {
            Some(Domain::Quad) => 12,
            _ => 14,
        },
        1 => 6,
        2 => 8,
        3 => 1,
        4 => 4,
        5 => 5,
        6 => 2,
        7 => 3,
        10 => 7,
        12 => 10,
        13 => 9,
        14 => 66,
        16 => 64,
        17 => 65,
        18 => 68,
        19 => 67,
        20 => 69,
        28 => 23,
        29 => 24,
        30 => 25,
        _ => 0,
    }
}

/// Where a text starts among others. Equal texts are stored once.
fn intern(texts: &mut List<(Text, u32)>, end: &mut u32, name: &Text) -> u32 {
    if let Some((_, at)) = texts.iter().find(|t| t.0 == *name) {
        return *at;
    }
    let at = *end;
    *end += name.len() as u32 + 1;
    texts.push((name.clone(), at));
    at
}

/// The part with one signature.
pub fn signature(s: &Signature, output: bool, domain: Option<Domain>) -> List<u8> {
    const HEADER: u32 = 8;
    const ELEMENT: u32 = 32;
    let mut out = list![];
    let count = s.elements.iter().map(|e| e.rows).sum();
    word(&mut out, count);
    word(&mut out, HEADER);
    let mut texts = List::new();
    let mut end = HEADER + count * ELEMENT;
    let mut rows: List<([u32; 6], u8, u8)> = List::new();
    for e in &s.elements {
        let name = intern(&mut texts, &mut end, &e.name);
        let col = if e.row.is_some() { e.col } else { 0 };
        let mask = ((1 << e.cols) - 1) << col;
        let used = e.used << col;
        // An output says what is never written, an input what is always read.
        let used = if output { !used & 0xf } else { used };
        for k in 0..e.rows {
            let fields = [
                e.stream as u32,
                name,
                e.index.wrapping_add(k),
                system_value(e.kind, domain, k),
                number(e.scalar) as u32,
                e.row.map_or(u32::MAX, |r| r + k),
            ];
            rows.push((fields, mask, used));
        }
    }
    rows.sort_by_key(|r| (r.0[0], r.0[5], r.0[1]));
    for (fields, mask, used) in &rows {
        for &f in fields {
            word(&mut out, f);
        }
        out.extend_from_slice(&[*mask, *used, 0, 0]);
        // The least precision, which is the one of the type.
        word(&mut out, 0);
    }
    for (t, _) in &texts {
        out.extend_from_slice(t.as_bytes());
        out.push(0);
    }
    align(&mut out);
    out
}

/// The number of the kind that is no stage: a library.
pub const LIBRARY: u32 = 6;

/// The kind of shader as the header of the program has it.
pub fn shader_kind(s: Stage) -> u32 {
    match s {
        Stage::Vertex => 1,
        Stage::Geometry => 2,
        Stage::Hull => 3,
        Stage::Domain => 4,
        Stage::Compute => 5,
        Stage::RayGeneration => 7,
        Stage::Intersection => 8,
        Stage::AnyHit => 9,
        Stage::ClosestHit => 10,
        Stage::Miss => 11,
        Stage::Callable => 12,
        Stage::Mesh => 13,
        Stage::Amplification => 14,
        Stage::Node => 15,
        _ => 0,
    }
}

fn resource(out: &mut List<u8>, r: &Record) {
    let ty = match (r.class, r.detail) {
        (Class::Sampler, _) => 1,
        (Class::Constant, _) => 2,
        (Class::Read, Detail::Raw | Detail::Scene) => 4,
        (Class::Read, Detail::Structured { .. }) => 5,
        (Class::Read, _) => 3,
        (Class::Unordered, Detail::Typed { .. }) => 6,
        (Class::Unordered, Detail::Raw) => 7,
        (Class::Unordered, _) if r.counter => 9,
        (Class::Unordered, _) => 8,
    };
    for n in [
        ty,
        r.space,
        r.first,
        r.last(),
        r.kind,
        r.wide_atomics as u32,
    ] {
        word(out, n);
    }
}

impl Reach {
    /// What depends on the view, in masks that cover whole registers.
    fn write_view(&self, rows: u32, out: &mut List<u8>) {
        for k in 0..rows.div_ceil(8) as usize {
            word(out, self.on_view.get(k).copied().unwrap_or(0));
        }
    }
    /// What depends on each component of the registers that come in.
    fn write_inputs(&self, (from, to): (u32, u32), out: &mut List<u8>) {
        for i in 0..from as usize * 4 {
            for k in 0..to.div_ceil(8) as usize {
                let mask = self.on_inputs.get(i).and_then(|m| m.get(k));
                word(out, mask.copied().unwrap_or(0));
            }
        }
    }
}

impl Emitter<'_> {
    /// The part from which the runtime makes the state of a pipeline.
    pub fn validation_part(
        &self,
        functions: &[FnId],
        d: &Dependencies,
        uses_view: bool,
    ) -> List<u8> {
        /// Bytes that say something about the whole program. Shader model 6.10 has two more numbers.
        const INFO: u32 = 52;
        const RESOURCE: u32 = 24;
        const ELEMENT: u32 = 16;
        let stage = self.stage();
        let mut texts: List<u8> = list![0];
        let mut indices: List<u32> = List::new();
        let mut elements: List<u8> = List::new();
        let sides = [Side::Input, Side::Output, Side::Patch].map(|s| self.side(s));
        for e in sides.iter().flat_map(|s| &s.elements) {
            describe(e, &mut texts, &mut indices, &mut elements);
        }
        let entry_name = texts.len() as u32;
        texts.extend_from_slice(self.names.get(self.entry.name).as_bytes());
        texts.push(0);
        align(&mut texts);

        let matrices = self.matrices_in(functions.iter().map(|&f| &self.out.funcs[f]));
        let matrices = matrices.part(&mut indices);

        let mut out = list![];
        let counts_shared = self.minor >= 10;
        word(&mut out, INFO + 8 * counts_shared as u32);
        // What only one kind of shader has.
        let mut own = [0u8; 16];
        let has_position = self.outputs.has(&[meaning::POSITION]) as u8;
        let shape = self.shape_of_stage();
        let setup = &self.entry.setup;
        let mut put = |numbers: &[u32]| {
            for (to, n) in own.as_chunks_mut().0.iter_mut().zip(numbers) {
                *to = n.to_le_bytes();
            }
        };
        // One more number behind these is about vertices in a geometry shader, and about the patch or the primitives in the others.
        let mut more = [0u8; 2];
        match stage {
            Stage::Vertex => own[0] = has_position,
            Stage::Geometry => {
                let streams = (1 << self.streams.len()) - 1;
                put(&[shape.takes, shape.streams, streams, has_position as u32]);
                more = (setup.vertices as u16).to_le_bytes();
            }
            Stage::Hull => {
                put(&[self.points(), setup.vertices, shape.divides, shape.divided]);
                more[0] = self.patch.rows[0] as u8;
            }
            Stage::Domain => {
                put(&[self.points(), has_position as u32, shape.divides]);
                more[0] = self.patch.rows[0] as u8;
            }
            Stage::Mesh => {
                let numbers = setup.vertices | setup.primitives << 16;
                put(&[
                    self.shared_bytes(self.out.vars.iter().map(|v| v.1)),
                    0,
                    self.mesh.payload,
                    numbers,
                ]);
                more = [self.patch.rows[0] as u8, self.topology() as u8];
            }
            Stage::Amplification => put(&[self.mesh.payload]),
            Stage::Fragment => {
                own[0] = self.outputs.has(&[
                    meaning::DEPTH,
                    meaning::DEPTH_LESS_EQUAL,
                    meaning::DEPTH_GREATER_EQUAL,
                ]) as u8;
                own[1] = self.inputs.runs_by_sample() as u8;
            }
            _ => {}
        }
        out.extend_from_slice(&own);
        // The fewest and the most lanes that a wave may have.
        let (fewest, most) = match self.entry.setup.lanes {
            0 => (0, u32::MAX),
            n => (n, n),
        };
        word(&mut out, fewest);
        word(&mut out, most);
        out.extend_from_slice(&[shader_kind(stage) as u8, uses_view as u8]);
        out.extend_from_slice(&more);
        out.extend(sides.map(|s| s.elements.len() as u8));
        out.push(self.inputs.rows[0] as u8);
        out.extend(self.outputs.rows.map(|n| n as u8));
        for n in self.group_size() {
            word(&mut out, n);
        }
        word(&mut out, entry_name);
        if counts_shared {
            word(
                &mut out,
                self.shared_bytes(self.out.vars.iter().map(|v| v.1)),
            );
            word(&mut out, !matrices.is_empty() as u32);
        }

        let bound = self.bound.declared().count() as u32;
        word(&mut out, bound);
        if bound > 0 {
            word(&mut out, RESOURCE);
            for class in [
                Class::Constant,
                Class::Sampler,
                Class::Read,
                Class::Unordered,
            ] {
                for r in self.bound.declared().filter(|r| r.class == class) {
                    resource(&mut out, r);
                }
            }
        }
        word(&mut out, texts.len() as u32);
        out.append(&mut texts);
        word(&mut out, indices.len() as u32);
        for i in indices {
            word(&mut out, i);
        }
        if !elements.is_empty() {
            word(&mut out, ELEMENT);
            out.append(&mut elements);
        }
        let to_patch = matches!(stage, Stage::Hull | Stage::Mesh);
        let (inputs, outputs, patch) = (self.inputs.rows[0], self.outputs.rows, self.patch.rows[0]);
        if uses_view {
            for (r, &rows) in d.outputs.iter().zip(&outputs) {
                r.write_view(rows, &mut out);
            }
            if let Some(p) = d.patch.as_ref().filter(|_| to_patch) {
                p.write_view(patch, &mut out);
            }
        }
        for (r, &rows) in d.outputs.iter().zip(&outputs) {
            r.write_inputs((inputs, rows), &mut out);
        }
        if let Some(p) = &d.patch {
            let rows = if to_patch {
                (inputs, patch)
            } else {
                (patch, outputs[0])
            };
            p.write_inputs(rows, &mut out);
        }
        out.extend_from_slice(&matrices);
        out
    }
}

fn describe(e: &Element, texts: &mut List<u8>, indices: &mut List<u32>, out: &mut List<u8>) {
    // The meaning of the others follows from their kind.
    let name = if e.kind == 0 && !e.name.is_empty() {
        let at = texts.len() as u32;
        texts.extend_from_slice(e.name.as_bytes());
        texts.push(0);
        at
    } else {
        0
    };
    word(out, name);
    // The numbers of the rows stand one after the other, and elements with the same ones share them.
    let own: List<u32> = (0..e.rows).map(|k| e.index.wrapping_add(k)).collect();
    word(out, run(indices, &own));
    let (row, place) = match e.row {
        Some(r) => (r as u8, 0x40 | e.col << 4),
        None => (0, 0),
    };
    out.extend_from_slice(&[e.rows as u8, row, e.cols | place, e.kind]);
    out.extend_from_slice(&[number(e.scalar), e.mode, e.stream << 4 | e.chosen, 0]);
}
