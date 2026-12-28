//! Memory whose addresses a program can keep in a pointer.
//!
//! Variables have slots, which are fast but have no address.
//! A variable whose address goes elsewhere lies here instead, as the bytes that a C compiler would give it.
//! The upper half of an address says which region it points into, and the buffers of the host have the small numbers.

use crate::host::Host;
use crate::layout::Leaf;
use crate::memory::{self, Pointer, Tag, leaf_offset};
use crate::program::undefined;
use slag_base::{List, Text};
use slag_ir::GlobalId;

/// The variables of the threads of a strand. The number of the strand is added.
const STACKS: u32 = 0x4000_0000;
const SHARED: u32 = 0x5000_0000;
const TABLES: u32 = 0x5800_0000;
const TEXTS: u32 = 0x5c00_0000;
/// The objects of classes, one after the other.
const HEAP: u32 = 0x6000_0000;
/// The memory of a parameter. The number of the global is added.
const PARAMS: u32 = 0x7000_0000;

/// Every variable starts at a multiple of this, so that an address has the alignment of any type.
pub const ALIGN: u64 = 16;

/// Bytes, with a mark for those that were never written.
#[derive(Clone, Debug, Default)]
pub struct Bytes {
    pub data: List<u8>,
    defined: List<bool>,
}

impl Bytes {
    pub fn len(&self) -> usize {
        self.data.len()
    }
    pub fn resize(&mut self, len: usize) {
        self.data.resize(len, 0);
        self.defined.resize(len, false);
    }
    /// How much of the memory of the host it takes.
    pub fn held(&self) -> usize {
        let Bytes { data, defined } = self;
        data.bytes() + defined.bytes()
    }
    pub fn append(&mut self, other: &Bytes) {
        self.data.extend(other.data.iter().copied());
        self.defined.extend(other.defined.iter().copied());
    }
    /// Appends a text and its end, and says where it starts.
    pub fn push_text(&mut self, text: &str) -> u64 {
        let at = self.data.len();
        self.data.extend(text.bytes().chain([0]));
        self.defined.resize(self.data.len(), true);
        at as u64
    }
    /// Writes the components of a value.
    pub fn put(&mut self, at: u64, leaves: &[Leaf], values: impl Iterator<Item = (u64, bool)>) {
        for (leaf, (value, defined)) in leaves.iter().zip(values) {
            let at = at + leaf.offset;
            memory::write(&mut self.data, at, leaf.kind, value);
            self.mark(at, *leaf, defined);
        }
    }
    fn mark(&mut self, at: u64, leaf: Leaf, defined: bool) {
        let at = usize::try_from(at).unwrap_or(usize::MAX);
        let end = at.saturating_add(memory::width(leaf.kind));
        if let Some(marks) = self.defined.get_mut(at..end) {
            marks.fill(defined);
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Regions {
    /// One for each strand. The variables of all calls that are running lie there one after the other, for one thread after the other.
    pub stacks: List<Bytes>,
    pub shared: Bytes,
    pub tables: Bytes,
    /// The texts of the program, each with a zero byte behind it.
    pub texts: Bytes,
    /// It only grows, because nothing says when an object is no longer needed.
    pub heap: Bytes,
}

/// The address of a byte in the variables of a strand.
pub fn on_stack(strand: u32, at: u64) -> Pointer {
    Pointer::device((STACKS as u64 + strand as u64) << 32 | at)
}
pub fn in_shared(at: u64) -> Pointer {
    Pointer::device((SHARED as u64) << 32 | at)
}
pub fn in_tables(at: u64) -> Pointer {
    Pointer::device((TABLES as u64) << 32 | at)
}
/// The address of a text, which is also its value.
pub fn in_texts(at: u64) -> u64 {
    (TEXTS as u64) << 32 | at
}
pub fn in_heap(at: u64) -> Pointer {
    Pointer::device((HEAP as u64) << 32 | at)
}

/// The number of the region and the place in it.
fn split(p: Pointer) -> (u32, u64) {
    ((p.offset >> 32) as u32, p.offset & u32::MAX as u64)
}

/// Whether it points into the variables of threads.
pub fn is_on_stack(p: Pointer) -> bool {
    p.tag == Tag::Device && (STACKS..SHARED).contains(&split(p).0)
}

/// Whether it points into something that a thread has made, which nothing outside of the run can see.
pub fn is_own(p: Pointer) -> bool {
    is_on_stack(p) || p.tag == Tag::Device && split(p).0 == HEAP
}

/// Whether it points into memory that the program has for itself.
pub fn belongs_to_program(p: Pointer) -> bool {
    p.tag == Tag::Device && (STACKS..PARAMS).contains(&split(p).0)
}

/// The parameter that an address points into.
pub fn param_of(p: Pointer) -> Option<GlobalId> {
    let index = split(p).0.checked_sub(PARAMS)?;
    (p.tag == Tag::Device).then_some(GlobalId(index))
}

/// The address behind a pointer into a buffer or parameter. Nothing else has one.
pub fn address_of(p: Pointer) -> Option<Pointer> {
    let region = match p.tag {
        Tag::Null => return Some(Pointer::device(0)),
        Tag::Device => return Some(p),
        Tag::Buffer => p.index,
        Tag::Param => PARAMS.checked_add(p.index)?,
        Tag::Local | Tag::Shared | Tag::Table => return None,
    };
    let is_inside = p.offset <= u32::MAX as u64;
    is_inside.then(|| Pointer::device((region as u64) << 32 | p.offset))
}

impl Regions {
    fn region(&self, p: Pointer) -> Option<&Bytes> {
        match split(p).0 {
            _ if p.tag != Tag::Device => None,
            SHARED => Some(&self.shared),
            TABLES => Some(&self.tables),
            TEXTS => Some(&self.texts),
            HEAP => Some(&self.heap),
            n => self.stacks.get(n.checked_sub(STACKS)? as usize),
        }
    }
    fn region_mut(&mut self, p: Pointer) -> Option<&mut Bytes> {
        match split(p).0 {
            _ if p.tag != Tag::Device => None,
            SHARED => Some(&mut self.shared),
            HEAP => Some(&mut self.heap),
            n => self.stacks.get_mut(n.checked_sub(STACKS)? as usize),
        }
    }
    /// The memory that a pointer into bytes points into, and the offset there.
    pub fn bytes_at<'a>(&'a self, host: &'a Host, p: Pointer) -> Option<(&'a [u8], u64)> {
        match self.region(p) {
            Some(r) => Some((&r.data, split(p).1)),
            None => host.bytes_at(p),
        }
    }
    pub fn bytes_at_mut<'a>(
        &'a mut self,
        host: &'a mut Host,
        p: Pointer,
    ) -> Option<(&'a mut [u8], u64)> {
        match self.region_mut(p) {
            Some(r) => Some((&mut r.data, split(p).1)),
            None => host.bytes_at_mut(p),
        }
    }
    /// The text that starts at an address. It is empty when there is nothing that can be read.
    pub fn text(&self, host: &Host, address: u64) -> Text {
        let mut out = Text::new();
        if let Some((bytes, at)) = self.bytes_at(host, Pointer::device(address)) {
            let from = usize::try_from(at).unwrap_or(usize::MAX);
            let rest = bytes.get(from..).unwrap_or_default();
            let end = rest.iter().position(|&b| b == 0).unwrap_or(rest.len());
            for part in rest[..end].utf8_chunks() {
                out.push_str(part.valid());
            }
        }
        out
    }
    /// Whether some component of a value was written. The host has given all of its own memory.
    pub fn is_defined(&self, p: Pointer, leaves: &[Leaf]) -> bool {
        let Some(r) = self.region(p) else {
            return true;
        };
        let at = split(p).1;
        leaves.iter().enumerate().any(|(k, leaf)| {
            let at = at + leaf_offset(p, *leaf, k);
            usize::try_from(at)
                .ok()
                .and_then(|at| r.defined.get(at).copied())
                .unwrap_or(false)
        })
    }
    /// Notes whether component `k` of a value has a content that the program wrote.
    pub fn define(&mut self, p: Pointer, leaf: Leaf, k: usize, defined: bool) {
        if let Some(r) = self.region_mut(p) {
            r.mark(split(p).1 + leaf_offset(p, leaf, k), leaf, defined);
        }
    }
    /// Makes a variable undefined.
    pub fn forget(&mut self, p: Pointer, leaves: &[Leaf]) {
        if let Some(r) = self.region_mut(p).filter(|_| is_on_stack(p)) {
            let nothing = leaves.iter().map(|l| (undefined(l.kind), false));
            r.put(split(p).1, leaves, nothing);
        }
    }
}
