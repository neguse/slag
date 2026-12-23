//! The parts of the container that tell the runtime about the program without a look at its code.

use super::depend::Dependencies;
use super::emit::Emitter;
use super::resource::{Class, Detail, Record};
use super::signature::{Element, Signature, meaning};
use slag_base::{List, Text, list};
use slag_ir::{Scalar, Stage};

fn word(out: &mut List<u8>, n: u32) {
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
fn system_value(kind: u8) -> u32 {
    match kind {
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
pub fn signature(s: &Signature, output: bool) -> List<u8> {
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
                0,
                name,
                e.index.wrapping_add(k),
                system_value(e.kind),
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
        Stage::Compute => 5,
        _ => 0,
    }
}

fn resource(out: &mut List<u8>, r: &Record) {
    let ty = match (r.class, r.detail) {
        (Class::Sampler, _) => 1,
        (Class::Constant, _) => 2,
        (Class::Read, Detail::Raw) => 4,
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

impl Emitter<'_> {
    /// The part from which the runtime makes the state of a pipeline.
    pub fn validation_part(&self, d: &Dependencies, uses_view: bool) -> List<u8> {
        const INFO: u32 = 52;
        const RESOURCE: u32 = 24;
        const ELEMENT: u32 = 16;
        let stage = self.stage();
        let mut texts: List<u8> = list![0];
        let mut indices: List<u32> = List::new();
        let mut elements: List<u8> = List::new();
        for e in self.inputs.elements.iter().chain(&self.outputs.elements) {
            describe(e, &mut texts, &mut indices, &mut elements);
        }
        let entry_name = texts.len() as u32;
        texts.extend_from_slice(self.names.get(self.entry.name).as_bytes());
        texts.push(0);
        align(&mut texts);

        let mut out = list![];
        word(&mut out, INFO);
        // What only one kind of shader has.
        let mut own = [0u8; 16];
        match stage {
            Stage::Vertex => own[0] = self.outputs.has(&[meaning::POSITION]) as u8,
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
        out.extend_from_slice(&[shader_kind(stage) as u8, uses_view as u8, 0, 0]);
        out.extend_from_slice(&[
            self.inputs.elements.len() as u8,
            self.outputs.elements.len() as u8,
            0,
            self.inputs.rows as u8,
            self.outputs.rows as u8,
            0,
            0,
            0,
        ]);
        for n in self.group_size() {
            word(&mut out, n);
        }
        word(&mut out, entry_name);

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
        // The masks cover whole registers.
        let words = self.outputs.rows.div_ceil(8) as usize;
        if uses_view {
            for k in 0..words {
                word(&mut out, d.on_view.get(k).copied().unwrap_or(0));
            }
        }
        if words > 0 {
            for i in 0..self.inputs.rows as usize * 4 {
                for k in 0..words {
                    let mask = d.on_inputs.get(i).and_then(|m| m.get(k));
                    word(&mut out, mask.copied().unwrap_or(0));
                }
            }
        }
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
    let known = indices.windows(own.len()).position(|w| w == &own[..]);
    let index = known.unwrap_or_else(|| {
        indices.extend_from_slice(&own);
        indices.len() - own.len()
    });
    word(out, index as u32);
    let (row, place) = match e.row {
        Some(r) => (r as u8, 0x40 | e.col << 4),
        None => (0, 0),
    };
    out.extend_from_slice(&[e.rows as u8, row, e.cols | place, e.kind]);
    out.extend_from_slice(&[number(e.scalar), e.mode, 0, 0]);
}
