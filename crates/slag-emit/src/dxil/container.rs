//! The container around the bitcode: parts with a name, behind a header with a digest of them all.

use super::hash::digest;
use slag_base::{List, list};

const MAGIC: &[u8; 4] = b"DXBC";
/// Bytes of the name and the digest. The digest covers everything behind them.
const HASHED: usize = 20;
const HEADER: usize = 32;
/// Bytes before the bitcode in the part that has the program.
const PROGRAM: usize = 24;

pub type Name = [u8; 4];

/// The part with the program.
pub const CODE: Name = *b"DXIL";
/// The part with the program and what it tells about its source.
pub const TOLD: Name = *b"ILDB";

/// Puts the parts together.
pub fn pack(parts: &[(Name, List<u8>)]) -> List<u8> {
    let mut out: List<u8> = list![];
    let word = |out: &mut List<u8>, n: usize| out.extend_from_slice(&(n as u32).to_le_bytes());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&[0; 16]);
    // The version of the format.
    word(&mut out, 1);
    let size: usize = parts.iter().map(|p| p.1.len() + 12).sum();
    word(&mut out, HEADER + size);
    word(&mut out, parts.len());
    let mut at = HEADER + parts.len() * 4;
    for (_, data) in parts {
        word(&mut out, at);
        at += 8 + data.len();
    }
    for (name, data) in parts {
        out.extend_from_slice(name);
        word(&mut out, data.len());
        out.extend_from_slice(data);
    }
    let digest = digest(&out[HASHED..]);
    out[4..HASHED].copy_from_slice(&digest);
    out
}

/// The part that holds the program: what kind of shader it is, the shader model, and the bitcode.
pub fn program(kind: u32, minor: u32, bitcode: &[u32]) -> List<u8> {
    let bytes = bitcode.len() * 4;
    let header = [
        kind << 16 | 6 << 4 | minor,
        ((bytes + PROGRAM) / 4) as u32,
        u32::from_le_bytes(*b"DXIL"),
        1 << 8 | minor,
        // From the name `DXIL` to the bitcode.
        16,
        bytes as u32,
    ];
    header
        .iter()
        .chain(bitcode)
        .flat_map(|w| w.to_le_bytes())
        .collect()
}

fn word(bytes: &[u8], at: usize) -> Option<usize> {
    let b = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
}

/// The parts of a container, or nothing if it is damaged. The digest has to be right.
pub fn unpack(bytes: &[u8]) -> Option<List<(Name, &[u8])>> {
    if bytes.get(..4)? != MAGIC || word(bytes, 24)? != bytes.len() {
        return None;
    }
    if digest(&bytes[HASHED..])[..] != bytes[4..HASHED] {
        return None;
    }
    let count = word(bytes, 28)?;
    let mut out = list![];
    for i in 0..count {
        let at = word(bytes, HEADER.checked_add(i.checked_mul(4)?)?)?;
        let name = bytes.get(at..at.checked_add(4)?)?;
        let from = at.checked_add(8)?;
        let data = bytes.get(from..from.checked_add(word(bytes, at + 4)?)?)?;
        out.push(([name[0], name[1], name[2], name[3]], data));
    }
    Some(out)
}

/// The bitcode of a container, with names and places in the source if it has them.
pub fn bitcode(bytes: &[u8]) -> Option<&[u8]> {
    let parts = unpack(bytes)?;
    let find = |name| parts.iter().find(|(n, _)| *n == name);
    let (_, program) = find(TOLD).or_else(|| find(CODE))?;
    program.get(PROGRAM..)
}
