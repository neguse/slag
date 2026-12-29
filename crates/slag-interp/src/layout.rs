//! How types lie in memory: that of the program itself, and that which it shares with the host.

use crate::rays;
use crate::tensor;
use crate::wave::MAX_WAVE;
use crate::{Fault, internal};
use slag_base::{List, Map, Span, Table};
use slag_ir::*;
use slag_layout::rules::{Style, Vectors};

/// The rules by which the program and the host share memory, where the types of the buffers name none.
///
/// The variables of the program itself always lie as a C compiler would have it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Memory {
    /// For constant buffers and the parameters that are data themselves.
    pub constants: Rules,
    /// For the elements of structured buffers.
    pub elements: Rules,
    /// For what is behind an address.
    pub pointees: Rules,
    /// For types that are read from raw buffers and written there.
    pub raw: Rules,
    /// What gets into a texel that has more components than its type.
    pub filler: Filler,
}

impl Default for Memory {
    /// That of a program for the CPU.
    fn default() -> Memory {
        Memory {
            constants: Rules::C,
            elements: Rules::C,
            pointees: Rules::C,
            raw: Rules::Scalar,
            filler: Filler::Zeros,
        }
    }
}

/// How large a type is, as a value and in memory that the host sees.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct TypeInfo {
    /// Components of a value. A pointer has two.
    pub slots: u64,
    pub size: u64,
    pub align: u64,
    /// The bytes from one value of this type to the next in a buffer or an array. The size may end before that.
    pub step: u64,
    /// Whether it is a resource or an array of resources.
    pub handles: bool,
}

impl TypeInfo {
    /// The bytes from one element of this type to the next in an array with this stride. Without a stride it is 0.
    ///
    /// The stride of an array of resources counts the handles of the target, which have another size than those here.
    pub fn distance(&self, stride: u32) -> u64 {
        match stride {
            s if s > 0 && !self.handles => s as u64,
            _ => self.step,
        }
    }
}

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
            let wave = match e.setup.lanes {
                0 => wave.clamp(1, MAX_WAVE),
                n => n,
            };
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

/// How many rows or columns a matrix stores whole, and how many components each of them has.
fn lines_of(rows: u8, cols: u8, major: Major) -> (u64, u64) {
    match major {
        Major::Row => (rows as u64, cols as u64),
        Major::Column => (cols as u64, rows as u64),
    }
}

fn round_up(n: u64, align: u64) -> u64 {
    n.div_ceil(align.max(1)).saturating_mul(align.max(1))
}

/// Where a field starts.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Place {
    pub slot: u64,
    pub offset: u64,
}

/// What one component of a value is, and where it lies in memory that the host sees.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Leaf {
    pub kind: Kind,
    pub offset: u64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Scalar(Scalar),
    /// A `bool` that takes up a whole word.
    WideBool,
    /// A resource, or any other value that is a single number.
    Handle,
    /// The first half of a pointer. Memory holds only the second half, an address.
    PointerBase,
    PointerOffset,
    /// A number of a query. A query without a ray is a value too, so nothing has to be written before it is read.
    Query,
    /// The address of the first element, which is the value of an array without a length. Memory has the elements in this place.
    Elements,
}

/// What an array without a length consists of.
pub(crate) fn elements_of(t: Type) -> Option<TypeId> {
    match t {
        Type::RuntimeArray { elem, .. } => Some(elem),
        _ => None,
    }
}

/// The places of all types and fields under one set of rules.
pub(crate) struct Layout {
    pub rules: Rules,
    style: Style,
    pub types: Table<TypeId, TypeInfo>,
    pub fields: Table<StructId, List<Place>>,
    /// The components of the types that instructions read, write or leave undefined.
    leaves: Map<TypeId, List<Leaf>>,
}

/// What is known while the types are placed.
struct Builder<'a, P: Expanded> {
    module: &'a Module<P>,
    style: Style,
    together: Together,
    types: Table<TypeId, Option<TypeInfo>>,
    /// The address of something without data has this alignment. That in `types` leaves out the fields without data.
    aligns: Table<TypeId, u64>,
    fields: Table<StructId, List<Place>>,
}

impl<P: Expanded> Builder<'_, P> {
    /// The layout of one type, unless the type states its own. `None` while a part of it is not known yet.
    fn info(&mut self, t: Type) -> Option<TypeInfo> {
        let info = |slots: u64, size: u64, align: u64| {
            Some(TypeInfo {
                slots,
                size,
                align,
                step: round_up(size, align.max(self.style.array_align as u64)),
                handles: false,
            })
        };
        let handle = |size: u64| {
            let mut i = info(1, size, 8)?;
            i.handles = true;
            Some(i)
        };
        match t {
            Type::Void => info(0, 0, 1),
            Type::CoopMat {
                scalar,
                rows,
                cols,
                scope,
                ..
            } => {
                let slots = (rows as u64 * cols as u64).div_ceil(self.together.of(scope));
                let component = self.style.scalar(scalar) as u64;
                info(slots, slots.saturating_mul(component), component)
            }
            Type::TensorLayout { .. } | Type::TensorView { .. } => {
                let slots = tensor::slots_of(t)?;
                info(slots, slots * 8, 8)
            }
            Type::Scalar(s) => {
                let size = self.style.scalar(s) as u64;
                info(1, size, size)
            }
            Type::Vector(s, n) => {
                let (size, align) = vector(self.style, s, n as u64);
                info(n as u64, size, align)
            }
            Type::Matrix {
                scalar,
                rows,
                cols,
                major,
            } => {
                let (lines, width) = lines_of(rows, cols, major);
                let (size, align) = vector(self.style, scalar, width);
                let align = align.max(self.style.array_align as u64);
                let whole = round_up(size, align) * (lines - 1) + size;
                let whole = match self.style.pad_arrays {
                    true => round_up(whole, align),
                    false => whole,
                };
                info(lines * width, whole, align)
            }
            Type::CoopVec { scalar, len } => {
                let component = self.style.scalar(scalar) as u64;
                info(len as u64, len as u64 * component, component)
            }
            Type::Array { elem, len, stride } => {
                let e = self.types[elem]?;
                let len = len as u64;
                let distance = e.distance(stride);
                let whole = distance.saturating_mul(len);
                // Without padding, what follows the array may start right behind its last element.
                let gap = match self.style.pad_arrays || stride > 0 || len == 0 {
                    true => 0,
                    false => distance - e.size,
                };
                let mut i = info(
                    e.slots.saturating_mul(len),
                    whole - gap,
                    e.align.max(self.style.array_align as u64),
                )?;
                i.handles = e.handles;
                Some(i)
            }
            Type::RuntimeArray { elem, .. } => {
                let align = self.types[elem]?.align;
                info(1, 0, align.max(self.style.array_align as u64))
            }
            Type::Struct(s) => self.structure(s),
            Type::Ptr { .. } => info(2, 8, 8),
            Type::RayQuery { .. } => info(rays::SLOTS as u64, rays::SLOTS as u64 * 8, 8),
            // The sizes are those of the C++ types with which upstream passes these resources.
            Type::StructuredBuffer { .. } | Type::ByteBuffer { .. } => handle(16),
            _ => handle(8),
        }
    }
    fn structure(&mut self, s: StructId) -> Option<TypeInfo> {
        let m = self.module;
        let def = &m.structs[s];
        // Where the source puts a field. Those without such a word follow the last of the others.
        let chosen = |f: &Field| {
            let of = |at| match at {
                At::Offset(n) => Some(n),
                _ => None,
            };
            let (at, _) = m.notes[f.note?].place(of)?;
            Some(at)
        };
        let mut places = List::new();
        let mut slots = 0u64;
        for f in &def.fields {
            places.push(Place {
                slot: slots,
                offset: 0,
            });
            slots = slots.saturating_add(self.types[f.ty]?.slots);
        }
        let (mut size, mut align) = (0u64, self.style.struct_align as u64);
        for wanted in [true, false] {
            for (f, p) in def.fields.iter().zip(&mut places) {
                let at = f.offset.or_else(|| chosen(f));
                if at.is_some() != wanted {
                    continue;
                }
                let i = self.types[f.ty]?;
                let is_nothing =
                    i.size == 0 && !matches!(m.types.get(f.ty), Type::RuntimeArray { .. });
                p.offset = match at {
                    Some(at) => at as u64,
                    None if is_nothing => round_up(size, self.aligns[f.ty]),
                    None => self.next(size, i),
                };
                // What has no data moves nothing that comes after it.
                if !is_nothing {
                    align = align.max(i.align);
                    size = size.max(p.offset.saturating_add(i.size));
                }
            }
        }
        match def.memory {
            Some(m) => (size, align) = (m.size as u64, m.align as u64),
            None if self.style.pad_structs => size = round_up(size, align),
            None => {}
        }
        self.fields[s] = places;
        Some(TypeInfo {
            slots,
            size,
            align,
            step: round_up(size, align.max(self.style.array_align as u64)),
            handles: false,
        })
    }
    /// The alignment of a type whose parts are known, which counts those without data too.
    fn whole_align(&self, t: Type, align: u64) -> u64 {
        match t {
            Type::Array { elem, .. } => align.max(self.aligns[elem]),
            Type::Struct(s) => {
                let fields = self.module.structs[s].fields.iter();
                fields.fold(align, |n, f| n.max(self.aligns[f.ty]))
            }
            _ => align,
        }
    }
    /// Where a field starts that follows `size` bytes.
    fn next(&self, size: u64, field: TypeInfo) -> u64 {
        let at = round_up(size, field.align);
        let crosses = |last: u64| at / 16 != last / 16;
        let last = at.saturating_add(field.size.saturating_sub(1));
        match self.style.rows && crosses(last) {
            true => round_up(at, 16),
            false => at,
        }
    }
}

/// The size and the alignment of a vector, or of a row or column that a matrix stores whole.
fn vector(style: Style, s: Scalar, n: u64) -> (u64, u64) {
    let component = style.scalar(s) as u64;
    let size = n * component;
    match style.vectors {
        Vectors::Packed => (size, component),
        Vectors::Aligned => (size, size.next_power_of_two()),
        Vectors::Padded => (size.next_power_of_two(), size.next_power_of_two()),
    }
}

impl Layout {
    /// Places all types. They may refer to later ones, so this repeats until nothing is missing.
    pub fn new<P: Expanded>(
        m: &Module<P>,
        rules: Rules,
        together: Together,
    ) -> Result<Layout, Fault> {
        let mut b = Builder {
            module: m,
            style: Style::of(rules),
            together,
            types: Table::new(),
            aligns: Table::new(),
            fields: Table::new(),
        };
        b.types.resize(m.types.len(), None);
        b.aligns.resize(m.types.len(), 1);
        b.fields.resize(m.structs.len(), List::new());
        loop {
            let mut progress = false;
            for (id, t) in m.types.iter() {
                if b.types[id].is_none() {
                    b.types[id] = b.info(t);
                    if let Some(i) = b.types[id] {
                        b.aligns[id] = b.whole_align(t, i.align);
                        progress = true;
                    }
                }
            }
            if let Some(types) = b.types.iter().map(|(_, t)| *t).collect() {
                return Ok(Layout {
                    rules,
                    style: b.style,
                    types,
                    fields: b.fields,
                    leaves: Map::new(),
                });
            }
            if !progress {
                return Err(internal(Span::NONE, "a type contains itself").into());
            }
        }
    }

    /// The bytes of a number.
    pub fn size_of(&self, s: Scalar) -> u64 {
        self.style.scalar(s) as u64
    }
    /// The bytes from one row or column that a matrix stores whole to the next.
    pub fn line_of(&self, s: Scalar, rows: u8, cols: u8, major: Major) -> u64 {
        let (_, width) = lines_of(rows, cols, major);
        let (size, align) = vector(self.style, s, width);
        round_up(size, align.max(self.style.array_align as u64))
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
        let kind_of = |s| match s {
            Scalar::Bool if self.style.bool_size == 4 => Kind::WideBool,
            s => Kind::Scalar(s),
        };
        let mut out = List::new();
        let mut open = List::from([(ty, 0u64)]);
        // The depth of the stack is that of the type, not of the machine's own stack.
        while let Some((ty, at)) = open.pop() {
            let info = &self.types[ty];
            if info.slots == 0 {
                // An array of empty structs can be longer than anything that the limit on slots allows.
                continue;
            }
            match m.types.get(ty) {
                Type::Struct(s) => {
                    let of_struct = &m.structs[s].fields;
                    for (f, p) in of_struct.iter().zip(&self.fields[s]).rev() {
                        open.push((f.ty, at + p.offset));
                    }
                }
                Type::Array { elem, len, stride } => {
                    let stride = self.types[elem].distance(stride);
                    for i in (0..len as u64).rev() {
                        open.push((elem, at + i * stride));
                    }
                }
                Type::Matrix {
                    scalar,
                    rows,
                    cols,
                    major,
                } => {
                    let distance = self.line_of(scalar, rows, cols, major);
                    for i in 0..rows as u64 * cols as u64 {
                        let (row, col) = (i / cols as u64, i % cols as u64);
                        let (line, k) = match major {
                            Major::Row => (row, col),
                            Major::Column => (col, row),
                        };
                        out.push(Leaf {
                            kind: kind_of(scalar),
                            offset: at + line * distance + k * self.size_of(scalar),
                        });
                    }
                }
                Type::Ptr { .. } => {
                    out.push(Leaf {
                        kind: Kind::PointerBase,
                        offset: at,
                    });
                    out.push(Leaf {
                        kind: Kind::PointerOffset,
                        offset: at,
                    });
                }
                Type::Void => {}
                Type::RuntimeArray { .. } => out.push(Leaf {
                    kind: Kind::Elements,
                    offset: at,
                }),
                t => {
                    let (kind, size) = match (t, t.scalar()) {
                        (_, Some(s)) => (kind_of(s), self.size_of(s)),
                        (Type::RayQuery { .. }, _) => (Kind::Query, 8),
                        _ => (Kind::Handle, 8),
                    };
                    for i in 0..info.slots {
                        out.push(Leaf {
                            kind,
                            offset: at + i * size,
                        });
                    }
                }
            }
        }
        out
    }
}
