//! A module in two files: the program for the driver, and the same one with all that it tells about its source for tools.
//!
//! A tool finds the second file by the identifier that both have.

use super::HEADER;
use super::asm::push_string;
use super::debug::SET;
use super::names::{debug, op};
use slag_base::digest::digest;
use slag_base::{List, Set, Text, text};

/// The digits of an identifier, which stand in for it while the module is written.
pub const NOTHING: &str = "0000000000000000000000000000000000000000";

/// The instructions: where each starts, and its words. The first one has the length and the number of the instruction.
fn insts(words: &[u32]) -> impl Iterator<Item = (usize, &[u32])> {
    let mut at = HEADER;
    core::iter::from_fn(move || {
        let start = at;
        let rest = words.get(start..)?;
        let len = (rest.first()? >> 16) as usize;
        at += len;
        (len != 0).then_some((start, rest.get(..len)?))
    })
}

fn op_of(i: &[u32]) -> u16 {
    i[0] as u16
}

/// The instructions that describe the source.
struct Told {
    /// The id under which the module has imported their set.
    set: Option<u32>,
}

impl Told {
    fn new(words: &[u32]) -> Told {
        let mut name = List::new();
        push_string(&mut name, SET);
        let is_import = |i: &[u32]| op_of(i) == op::ExtInstImport && i[2..] == name[..];
        let set = insts(words).find(|(_, i)| is_import(i));
        Told {
            set: set.map(|(_, i)| i[1]),
        }
    }
    fn has(&self, i: &[u32]) -> bool {
        op_of(i) == op::ExtInst && Some(i[3]) == self.set
    }
    fn is_identity(&self, i: &[u32]) -> bool {
        self.has(i) && i[4] == debug::DebugBuildIdentifier
    }
}

/// Gives a module without a word about its source, and puts the identifier into the module itself.
///
/// Only a module that describes its source with instructions of its own has one.
pub fn separate(full: &mut [u32]) -> List<u32> {
    let told = Told::new(full);
    let identity = insts(full).find(|(_, i)| told.is_identity(i));
    let text = identity.map(|(_, i)| i[5]);
    let place = insts(full).find(|(_, i)| op_of(i) == op::String && Some(i[1]) == text);
    if let Some((at, _)) = place {
        let mut bytes: List<u8> = List::new();
        for w in full.iter() {
            bytes.extend_from_slice(&w.to_le_bytes());
        }
        let mut name: Text = text!("{}", digest(&bytes));
        name.truncate(NOTHING.len());
        let mut words = List::new();
        push_string(&mut words, &name);
        full[at + 2..][..words.len()].copy_from_slice(&words);
    }

    // The texts that the program itself prints are in the same section as those of the description.
    let mut used: Set<u32> = Set::new();
    for (_, i) in insts(full).filter(|(_, i)| op_of(i) == op::ExtInst) {
        if !told.has(i) || told.is_identity(i) {
            for &id in &i[5..] {
                used.insert(id);
            }
        }
    }
    let mut out: List<u32> = full[..HEADER.min(full.len())].into();
    for (_, i) in insts(full) {
        let is_out = match op_of(i) {
            op::Source
            | op::SourceContinued
            | op::Name
            | op::MemberName
            | op::Line
            | op::NoLine => true,
            op::String => !used.contains(&i[1]),
            op::ExtInst => told.has(i) && !told.is_identity(i),
            _ => false,
        };
        if !is_out {
            out.extend_from_slice(i);
        }
    }
    out
}
