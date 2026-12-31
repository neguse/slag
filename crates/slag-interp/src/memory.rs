//! Pointers, and reading and writing what they point to.

use crate::host::{Handle, Host};
use crate::layout::Kind;
use crate::regions::param_of;
use crate::scalar;
use crate::shapes::ShapeId;
use slag_base::List;
use slag_ir::{Atomic, GlobalId, Scalar};

/// Which memory a pointer points into.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Tag {
    /// Outside of everything. Reading gives zero.
    Null,
    /// Memory that each thread has for itself. Offsets count slots here and in the next two.
    Local,
    Shared,
    /// Constants of the module.
    Table,
    /// A buffer. Offsets count bytes here and in the next two.
    /// In a buffer or a parameter only the lower half does. The upper one counts the resources that have no bytes.
    Buffer,
    /// The memory of a parameter.
    Param,
    /// The offset is an address.
    Device,
}

/// The value of a pointer, which takes two components.
///
/// An index that is out of range makes a pointer null, so that nothing after it can lead back into range.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pointer {
    pub tag: Tag,
    /// The buffer or parameter.
    pub index: u32,
    /// What it points to looks like this. 0 means that only the type of the pointer says so.
    pub shape: ShapeId,
    pub offset: u64,
}

pub const NULL: Pointer = Pointer {
    tag: Tag::Null,
    index: 0,
    shape: 0,
    offset: 0,
};

impl Pointer {
    pub fn new(tag: Tag, index: u32, offset: u64) -> Pointer {
        Pointer {
            tag,
            index,
            shape: 0,
            offset,
        }
    }
    pub fn shaped(self, shape: ShapeId) -> Pointer {
        Pointer { shape, ..self }
    }
    pub fn device(address: u64) -> Pointer {
        Pointer::new(Tag::Device, 0, address)
    }
    pub fn words(self) -> [u64; 2] {
        let base = self.index as u64 | (self.tag as u64) << 28 | (self.shape as u64) << 32;
        [base, self.offset]
    }
    pub fn from_words(base: u64, offset: u64) -> Pointer {
        let tag = match base >> 28 & 15 {
            1 => Tag::Local,
            2 => Tag::Shared,
            3 => Tag::Table,
            4 => Tag::Buffer,
            5 => Tag::Param,
            6 => Tag::Device,
            _ => Tag::Null,
        };
        Pointer {
            tag,
            index: base as u32 & 0xfff_ffff,
            shape: (base >> 32) as u32,
            offset,
        }
    }
    /// The same memory, so many bytes further on.
    pub fn moved(self, by: u64) -> Pointer {
        self.advanced(by, 0)
    }
    /// The same, and past so many resources without bytes.
    pub fn advanced(self, bytes: u64, bound: u64) -> Pointer {
        let offset = match self.tag {
            Tag::Buffer | Tag::Param => {
                // No buffer has its last byte there, so what does not fit stays outside instead of running into the other half.
                let half = |n: u64| n.min(u32::MAX as u64);
                half(self.at().wrapping_add(bytes)) | half((self.offset >> 32) + half(bound)) << 32
            }
            _ => self.offset.wrapping_add(bytes),
        };
        Pointer { offset, ..self }
    }
    /// The byte in a buffer or a parameter.
    pub fn at(self) -> u64 {
        self.offset & u32::MAX as u64
    }
}

/// Numbers in slots, with a mark for those that were never written.
#[derive(Clone, Debug, Default)]
pub struct Slots {
    pub data: List<u64>,
    pub defined: List<bool>,
}

impl Slots {
    pub fn clear(&mut self) {
        self.data.clear();
        self.defined.clear();
    }
    pub fn resize(&mut self, len: usize) {
        self.data.resize(len, 0);
        self.defined.resize(len, false);
    }
    pub fn bytes(&self) -> usize {
        let Slots { data, defined } = self;
        data.bytes() + defined.bytes()
    }
    pub fn fill(&mut self, from: &[(u64, bool)]) {
        self.clear();
        self.data.extend(from.iter().map(|v| v.0));
        self.defined.extend(from.iter().map(|v| v.1));
    }
    #[inline]
    pub fn put(&mut self, at: usize, value: u64, defined: bool) {
        self.data[at] = value;
        self.defined[at] = defined;
    }
    /// The same for a place that comes from a pointer, which can outlive the call that its variable belonged to. Says whether the place exists.
    #[inline]
    pub fn try_put(&mut self, at: usize, value: u64, defined: bool) -> bool {
        let inside = at < self.data.len();
        if inside {
            self.put(at, value, defined);
        }
        inside
    }
}

/// How many bytes a component takes. The other half of a pointer has no place of its own.
pub fn width(kind: Kind) -> usize {
    match kind {
        Kind::Scalar(s) => s.bits().div_ceil(8) as usize,
        Kind::WideBool => 4,
        Kind::PointerBase | Kind::Bound | Kind::ArrayBase | Kind::ArrayOffset => 0,
        Kind::Handle | Kind::PointerOffset | Kind::Query => 8,
    }
}

/// Reads one component, or nothing when it is not inside.
pub fn read(bytes: &[u8], at: u64, kind: Kind) -> Option<u64> {
    match kind {
        Kind::PointerBase => return Some(Pointer::device(0).words()[0]),
        // These are not in the bytes.
        Kind::Bound | Kind::ArrayBase | Kind::ArrayOffset => return None,
        _ => {}
    }
    let at = usize::try_from(at).ok()?;
    let part = bytes.get(at..at.checked_add(width(kind))?)?;
    let mut word = [0; 8];
    word[..part.len()].copy_from_slice(part);
    let bits = u64::from_le_bytes(word);
    Some(match kind {
        Kind::Scalar(s) => s.wrap(bits),
        Kind::WideBool => (bits != 0) as u64,
        _ => bits,
    })
}

/// Writes one component and says whether it was inside.
pub fn write(bytes: &mut [u8], at: u64, kind: Kind, value: u64) -> bool {
    if matches!(kind, Kind::Bound | Kind::ArrayBase | Kind::ArrayOffset) {
        return false;
    }
    let width = width(kind);
    let place = usize::try_from(at)
        .ok()
        .and_then(|at| bytes.get_mut(at..at.checked_add(width)?));
    if let Some(p) = place {
        p.copy_from_slice(&value.to_le_bytes()[..width]);
        return true;
    }
    false
}

/// The slot of component `i` of what a pointer points to, for lane `t` of memory that is `width` lanes wide.
pub fn slot_index(p: Pointer, i: usize, width: usize, t: usize) -> usize {
    let at = p
        .offset
        .saturating_add(i as u64)
        .saturating_mul(width as u64);
    usize::try_from(at.saturating_add(t as u64)).unwrap_or(usize::MAX)
}

impl Host {
    /// The memory that a pointer into bytes points into, and the offset there.
    pub(crate) fn bytes_at(&self, p: Pointer) -> Option<(&[u8], u64)> {
        let buffer = |index: u64| self.buffer(Handle(index)).map(|b| &b.bytes[..]);
        match p.tag {
            Tag::Buffer => Some((buffer(p.index as u64)?, p.at())),
            Tag::Param => Some((self.param(GlobalId(p.index))?, p.at())),
            Tag::Device => match param_of(p) {
                Some(g) => Some((self.param(g)?, p.at())),
                None => Some((buffer(p.offset >> 32)?, p.at())),
            },
            _ => None,
        }
    }
    /// The resource without bytes with a number from here on. Nothing that is only an address leads to one.
    pub(crate) fn bound_at(&self, p: Pointer, number: u32) -> Option<Handle> {
        let bound = match p.tag {
            Tag::Buffer => &self.buffer(Handle(p.index as u64))?.bound,
            Tag::Param => self.bound(GlobalId(p.index))?,
            _ => return None,
        };
        let number = u32::try_from((p.offset >> 32) + number as u64).ok()?;
        Some(bound.get(&number).copied().unwrap_or_default())
    }
    pub(crate) fn bytes_at_mut(&mut self, p: Pointer) -> Option<(&mut [u8], u64)> {
        match p.tag {
            Tag::Buffer => {
                let b = self.buffer_mut(Handle(p.index as u64))?;
                Some((&mut b.bytes, p.at()))
            }
            Tag::Param => Some((self.param_mut(GlobalId(p.index))?, p.at())),
            Tag::Device => match param_of(p) {
                Some(g) => Some((self.param_mut(g)?, p.at())),
                None => {
                    let b = self.buffer_mut(Handle(p.offset >> 32))?;
                    Some((&mut b.bytes, p.at()))
                }
            },
            _ => None,
        }
    }
}

/// What an atomic instruction leaves in memory. `None` means that it writes nothing or does not exist for the type.
pub fn atomic(op: Atomic, s: Scalar, old: u64, value: u64, compare: u64) -> Option<u64> {
    let int = s.is_int();
    Some(match op {
        Atomic::Load => return None,
        Atomic::Store | Atomic::Exchange => value,
        // Floats are compared by their bits, as the hardware does.
        Atomic::CompareExchange if old == compare => value,
        Atomic::CompareExchange => return None,
        Atomic::Add => scalar::add(s, old, value),
        Atomic::Sub => scalar::sub(s, old, value),
        Atomic::Min => scalar::min(s, old, value),
        Atomic::Max => scalar::max(s, old, value),
        Atomic::And if int => old & value,
        Atomic::Or if int => old | value,
        Atomic::Xor if int => old ^ value,
        _ => return None,
    })
}
