//! The part of a library that tells the runtime about its functions and resources without a look at the code.
//!
//! It has tables of records, and what records refer to by a place: texts and lists of numbers.

use super::algebra::{Matrices, place};
use super::emit::Emitter;
use super::library::Made;
use super::nodes::NodeTables;
use super::resource::Class;
use slag_base::{List, Map, Text, list};

/// The version of the format.
const VERSION: u32 = 0x10;
/// The place of nothing.
const NONE: u32 = u32::MAX;

/// The numbers of the tables.
const TEXTS: u32 = 1;
const LISTS: u32 = 2;
const RESOURCES: u32 = 3;
const FUNCTIONS: u32 = 4;
/// What a function does with matrices: pairs of the number of a table and a list of its rows.
const PROPERTIES: u32 = 22;
const EXTENTS: u32 = 23;
/// The first of the tables that [`Matrices::tables`] gives, which have the numbers from here on.
const MATRICES: u32 = 24;

pub struct Texts {
    bytes: List<u8>,
    known: Map<Text, u32>,
}

impl Texts {
    /// The place of a text, which ends with a zero.
    pub fn add(&mut self, s: &str) -> u32 {
        if let Some(&at) = self.known.get(s) {
            return at;
        }
        let at = self.bytes.len() as u32;
        self.bytes.extend_from_slice(s.as_bytes());
        self.bytes.push(0);
        self.known.insert(s.into(), at);
        at
    }
}

#[derive(Default)]
pub struct Lists {
    words: List<u32>,
    known: Map<List<u32>, u32>,
}

impl Lists {
    /// The place of a list, which starts with its length.
    pub fn add(&mut self, list: List<u32>) -> u32 {
        if let Some(&at) = self.known.get(&list) {
            return at;
        }
        let at = self.words.len() as u32;
        self.words.push(list.len() as u32);
        self.words.extend_from_slice(&list);
        self.known.insert(list, at);
        at
    }
}

/// The records of a table, in which equal ones stand once.
#[derive(Default)]
pub struct Rows {
    pub all: List<List<u32>>,
    known: Map<List<u32>, u32>,
}

impl Rows {
    /// The place of a record.
    pub fn add(&mut self, row: List<u32>) -> u32 {
        if let Some(&at) = self.known.get(&row) {
            return at;
        }
        let at = self.all.len() as u32;
        self.all.push(row.clone());
        self.known.insert(row, at);
        at
    }
}

/// The tables about matrices. All functions use the same rows.
#[derive(Default)]
struct Algebra {
    properties: List<List<u32>>,
    extents: List<List<u32>>,
    tables: [List<List<u32>>; 6],
}

impl Algebra {
    /// The place of the list of what a function does with matrices.
    fn add(&mut self, m: &Matrices, lists: &mut Lists) -> u32 {
        let mut own = List::new();
        for (n, rows) in m.tables().into_iter().enumerate() {
            if rows.is_empty() {
                continue;
            }
            let mut places = List::new();
            for r in rows {
                let mut words = List::new();
                if let Some(extents) = r.extents {
                    let extents = extents
                        .iter()
                        .map(|e| place(&mut self.extents, e[..].into()));
                    words.push(lists.add(extents.collect()));
                }
                words.push(u32::from_le_bytes(r.kinds));
                places.push(place(&mut self.tables[n], words));
            }
            let property = list![n as u32 + 1, lists.add(places)];
            own.push(place(&mut self.properties, property));
        }
        match own.is_empty() {
            true => NONE,
            false => lists.add(own),
        }
    }
}

fn bytes(words: &[u32]) -> List<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

/// A table with records of equal size.
pub fn table(records: &[List<u32>]) -> List<u8> {
    let Some(first) = records.first() else {
        return List::new();
    };
    let mut out = bytes(&[records.len() as u32, first.len() as u32 * 4]);
    for r in records {
        out.extend_from_slice(&bytes(r));
    }
    out
}

/// The content of the part. The validator makes it again from the module, and compares each byte.
pub fn describe(e: &Emitter, functions: &[Made]) -> List<u8> {
    let mut texts = Texts {
        bytes: list![0],
        known: Map::from_iter([(Text::new(), 0)]),
    };
    // The places of the records of the module, in the order of the table.
    let mut order: List<u32> = List::new();
    let mut resources = List::new();
    for class in [
        Class::Constant,
        Class::Sampler,
        Class::Read,
        Class::Unordered,
    ] {
        for (k, r) in e.bound.records.iter().enumerate() {
            if !r.is_used || r.in_heap || r.class != class {
                continue;
            }
            order.push(k as u32);
            const COHERENT: u32 = 1;
            const COUNTER: u32 = 2;
            const ORDERED: u32 = 4;
            const WIDE_ATOMICS: u32 = 16;
            let flags = [
                (r.coherent, COHERENT),
                (r.counter, COUNTER),
                (r.ordered, ORDERED),
                (r.wide_atomics, WIDE_ATOMICS),
            ];
            let flags = flags.iter().filter(|f| f.0 && class == Class::Unordered);
            resources.push(list![
                class as u32,
                r.kind,
                r.id,
                r.space,
                r.first,
                r.last(),
                texts.add(e.names.get(e.m.globals[r.global].name)),
                flags.fold(0, |n, f| n | f.1),
            ]);
        }
    }
    let mut lists = Lists::default();
    let mut rows = List::new();
    let mut algebra = Algebra::default();
    let mut nodes = NodeTables::default();
    for made in functions {
        let about = &made.about;
        let name = texts.add(&about.name);
        let places = (0u32..).zip(&order).filter(|(_, k)| made.uses(**k));
        let places: List<u32> = places.map(|(n, _)| n).collect();
        let used = match places.is_empty() {
            true => NONE,
            false => lists.add(places),
        };
        let node = match &about.node {
            Some(node) => nodes.add(node, &mut texts, &mut lists),
            None => NONE,
        };
        let is_program_entry = about.node.as_ref().is_some_and(|n| n.is_program_entry);
        let properties = algebra.add(&made.matrices, &mut lists);
        let mut row = list![
            name,
            // The name before the types of the parameters were added to it, which are not in these names.
            name,
            used,
            // Functions of other libraries.
            NONE,
            about.kind,
            about.passed[0],
            about.passed[1],
            about.features as u32,
            (about.features >> 32) as u32,
            1 << about.kind,
            about.kind << 16 | 6 << 4 | about.minor as u32,
            // The fewest and the most lanes of a wave.
            about.lanes as u32 | (about.lanes as u32) << 8 | (is_program_entry as u32) << 16,
            node,
        ];
        if e.minor >= 10 {
            row.push(properties);
        }
        rows.push(row);
    }
    let parts = [
        (TEXTS, texts.bytes),
        (RESOURCES, table(&resources)),
        (FUNCTIONS, table(&rows)),
        (LISTS, bytes(&lists.words)),
    ];
    let algebra_parts = [
        (PROPERTIES, table(&algebra.properties)),
        (EXTENTS, table(&algebra.extents)),
    ];
    let matrices = (MATRICES..).zip(algebra.tables.iter().map(|t| table(t)));
    let parts = parts.into_iter().chain(nodes.parts());
    let parts = parts.chain(algebra_parts).chain(matrices);
    let parts: List<(u32, List<u8>)> = parts.filter(|p| !p.1.is_empty()).collect();
    let mut out = bytes(&[VERSION, parts.len() as u32]);
    let mut at = out.len() + parts.len() * 4;
    for (_, content) in &parts {
        out.extend_from_slice(&(at as u32).to_le_bytes());
        at += 8 + content.len().next_multiple_of(4);
    }
    for (number, mut content) in parts {
        content.resize(content.len().next_multiple_of(4), 0);
        out.extend_from_slice(&bytes(&[number, content.len() as u32]));
        out.extend_from_slice(&content);
    }
    out
}
