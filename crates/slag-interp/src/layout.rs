//! What values consist of, whatever memory they come from.

use crate::rays;
use crate::tensor;
use crate::wave::MAX_WAVE;
use crate::{Fault, internal};
use slag_base::{List, Map, Span, Table};
use slag_ir::*;

/// The fewest threads that a wave and a group can have. They share a cooperative matrix, so a thread needs the more room the fewer they are.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Together {
    wave: u64,
    group: u64,
}

impl Together {
    pub fn find<P: Expanded>(m: &Module<P>, wave: u32) -> Together {
        let mut least: Option<Together> = None;
        for (_, e) in m.entries.iter().filter(|(_, e)| e.stage == Stage::Compute) {
            let threads = e.threads.map(|t| u64::from(t.known().unwrap_or(1)));
            let group = threads.iter().fold(1, |n: u64, &t| n.saturating_mul(t));
            let asked = e.setup.lanes.choice();
            let wave = asked.unwrap_or_else(|| wave.clamp(1, MAX_WAVE));
            let own = Together {
                wave: group.min(wave as u64),
                group,
            };
            let least = least.get_or_insert(own);
            least.wave = least.wave.min(own.wave);
            least.group = least.group.min(own.group);
        }
        least.unwrap_or(Together { wave: 1, group: 1 })
    }
    fn of(self, scope: Scope) -> u64 {
        match scope {
            Scope::Subgroup => self.wave,
            Scope::Workgroup => self.group,
            _ => 1,
        }
        .max(1)
    }
}

/// One component of a value, and where it lies in memory that has bytes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Leaf {
    pub kind: Kind,
    /// What is behind a handle, or the array itself, as a number for [`crate::shapes::Memory`].
    pub shape: u32,
    /// How many resources without bytes come before it.
    pub bound: u32,
    pub offset: u64,
}

impl Leaf {
    pub const fn new(kind: Kind, offset: u64) -> Leaf {
        Leaf {
            kind,
            shape: 0,
            bound: 0,
            offset,
        }
    }
    /// A handle together with the shape of what is in the buffer.
    pub fn named(&self, handle: u64) -> u64 {
        handle & u32::MAX as u64 | (self.shape as u64) << 32
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Scalar(Scalar),
    /// A `bool` that takes up a whole word.
    WideBool,
    /// A resource whose number is in the bytes, or any other value that is a single number.
    Handle,
    /// A resource that has no bytes. The host keeps its number beside them.
    Bound,
    /// The first half of a pointer. Memory holds only the second half, an address.
    PointerBase,
    PointerOffset,
    /// A number of a query. A query without a ray is a value too, so nothing has to be written before it is read.
    Query,
    /// The halves of the pointer that is the value of an array without a length. Memory has the elements in this place.
    ArrayBase,
    ArrayOffset,
}

/// What an array without a length consists of.
pub(crate) fn elements_of(t: Type) -> Option<TypeId> {
    match t {
        Type::RuntimeArray { elem, .. } => Some(elem),
        _ => None,
    }
}

/// How many components the types have, and at which one each field starts.
pub(crate) struct Values {
    pub slots: Table<TypeId, u64>,
    pub fields: Table<StructId, List<u64>>,
    /// The components of the types that instructions read, write or leave undefined.
    leaves: Map<TypeId, List<Leaf>>,
}

impl Values {
    /// Counts all types. They may refer to later ones, so this repeats until nothing is missing.
    pub fn new<P: Expanded>(m: &Module<P>, together: Together) -> Result<Values, Fault> {
        let mut slots: Table<TypeId, Option<u64>> = Table::new();
        slots.resize(m.types.len(), None);
        let mut fields = Table::new();
        fields.resize(m.structs.len(), List::new());
        loop {
            let mut progress = false;
            for (id, t) in m.types.iter() {
                if slots[id].is_none() {
                    slots[id] = count(m, t, together, &slots, &mut fields);
                    progress |= slots[id].is_some();
                }
            }
            if let Some(slots) = slots.iter().map(|(_, n)| *n).collect() {
                return Ok(Values {
                    slots,
                    fields,
                    leaves: Map::new(),
                });
            }
            if !progress {
                return Err(internal(Span::NONE, "a type contains itself").into());
            }
        }
    }
    pub fn leaves(&self, ty: TypeId) -> &[Leaf] {
        self.leaves.get(&ty).map_or(&[], |l| &l[..])
    }
    /// Finds the components of a type before anybody asks for them.
    pub fn need_leaves<P: Expanded>(&mut self, m: &Module<P>, ty: TypeId) {
        if !self.leaves.contains_key(&ty) {
            let leaves = self.flatten(m, ty);
            self.leaves.insert(ty, leaves);
        }
    }
    /// The components of a type in the order of its slots.
    fn flatten<P: Expanded>(&self, m: &Module<P>, ty: TypeId) -> List<Leaf> {
        let mut out = List::new();
        let mut open = List::from([ty]);
        // The depth of the stack is that of the type, not of the machine's own stack.
        while let Some(ty) = open.pop() {
            let slots = self.slots[ty];
            if slots == 0 {
                // An array of empty structs can be longer than anything that the limit on slots allows.
                continue;
            }
            let kind = match m.types.get(ty) {
                Type::Struct(s) => {
                    open.extend(m.structs[s].fields.iter().rev().map(|f| f.ty));
                    continue;
                }
                Type::Array { elem, len, .. } => {
                    open.extend((0..len).map(|_| elem));
                    continue;
                }
                Type::Ptr { .. } => {
                    out.push(Leaf::new(Kind::PointerBase, 0));
                    out.push(Leaf::new(Kind::PointerOffset, 0));
                    continue;
                }
                Type::RuntimeArray { .. } => {
                    out.push(Leaf::new(Kind::ArrayBase, 0));
                    out.push(Leaf::new(Kind::ArrayOffset, 0));
                    continue;
                }
                Type::RayQuery { .. } => Kind::Query,
                t => t.scalar().map_or(Kind::Handle, Kind::Scalar),
            };
            out.extend((0..slots).map(|_| Leaf::new(kind, 0)));
        }
        out
    }
}

/// The components of one type. `None` while a part of it is not known yet.
fn count<P: Expanded>(
    m: &Module<P>,
    t: Type,
    together: Together,
    slots: &Table<TypeId, Option<u64>>,
    fields: &mut Table<StructId, List<u64>>,
) -> Option<u64> {
    Some(match t {
        Type::Void => 0,
        Type::CoopMat {
            rows, cols, scope, ..
        } => (rows as u64 * cols as u64).div_ceil(together.of(scope)),
        Type::TensorLayout { .. } | Type::TensorView { .. } => tensor::slots_of(t)?,
        Type::Vector(_, n) => n as u64,
        Type::Matrix { rows, cols, .. } => rows as u64 * cols as u64,
        Type::CoopVec { len, .. } => len as u64,
        Type::Array { elem, len, .. } => slots[elem]?.saturating_mul(len as u64),
        // The value of an array without a length is a pointer to it.
        Type::Ptr { .. } | Type::RuntimeArray { .. } => 2,
        Type::RayQuery { .. } => rays::SLOTS as u64,
        Type::Struct(s) => {
            let mut starts = List::new();
            let mut all = 0u64;
            for f in &m.structs[s].fields {
                starts.push(all);
                all = all.saturating_add(slots[f.ty]?);
            }
            fields[s] = starts;
            all
        }
        _ => 1,
    })
}
