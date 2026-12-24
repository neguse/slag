//! What is known about a module before it runs: sizes of types, places of values, and constants.

use crate::exposed::Exposed;
use crate::memory::{Pointer, Tag};
use crate::moves;
use crate::rays;
use crate::regions::{self, Bytes};
use crate::tensor;
use crate::wave::MAX_WAVE;
use crate::{Fault, MAX_SLOTS, Options, internal};
use slag_base::{Diag, Id, List, Map, Names, Span, Table, text};
use slag_ir::*;

/// How large a type is, as a value and in memory that the host sees.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct TypeInfo {
    /// Components of a value. A pointer has two.
    pub slots: u64,
    pub size: u64,
    pub align: u64,
    /// Whether it is a resource or an array of resources.
    pub handles: bool,
}

impl TypeInfo {
    /// The bytes from one value of this type to the next in a buffer. The size of a struct with a layout may end before that.
    pub fn step(&self) -> u64 {
        round_up(self.size, self.align)
    }
    /// The bytes from one element of this type to the next in an array with this stride. Without a stride it is 0.
    ///
    /// The stride of an array of resources counts the handles of the target, which have another size than those here.
    pub fn distance(&self, stride: u32) -> u64 {
        match stride {
            s if s > 0 && !self.handles => s as u64,
            _ => round_up(self.size, self.align),
        }
    }
}

/// The fewest threads that a wave and a group can have. They share a cooperative matrix, so a thread needs the more room the fewer they are.
#[derive(Clone, Copy, Debug)]
struct Together {
    wave: u64,
    group: u64,
}

impl Together {
    fn find<P: Expanded>(m: &Module<P>, wave: u32) -> Together {
        let mut least: Option<Together> = None;
        for (_, e) in m.entries.iter().filter(|(_, e)| e.stage == Stage::Compute) {
            let threads = e.threads.map(|t| u64::from(t.known().unwrap_or(1)));
            let group = threads.iter().fold(1, |n: u64, &t| n.saturating_mul(t));
            let wave = match e.setup.lanes {
                0 => wave.clamp(1, MAX_WAVE),
                n => n,
            };
            let own = Together {
                wave: group.min(wave.into()),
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

/// How types lie in one kind of memory.
#[derive(Clone, Copy)]
struct Style {
    wide_bool: bool,
    /// Whether vectors are aligned to more than their components.
    aligned_vectors: bool,
    /// Whether a struct fills the bytes up to its alignment.
    pads_structs: bool,
}

impl Style {
    /// Everything that the host shares with the program, except raw buffers.
    const C: Style = Style {
        wide_bool: false,
        aligned_vectors: false,
        pads_structs: true,
    };
    /// Raw buffers, where a `bool` is a whole word on every target.
    fn of_raw(rules: Rules) -> Style {
        let is_std430 = rules == Rules::Std430;
        Style {
            wide_bool: true,
            aligned_vectors: is_std430,
            pads_structs: is_std430,
        }
    }
    fn size_of(&self, s: Scalar) -> u64 {
        match s {
            Scalar::Bool if self.wide_bool => 4,
            s => s.bits().div_ceil(8) as u64,
        }
    }
    /// The alignment of a vector with this many bytes and components of this size, or of such a line of a matrix.
    fn align_of(&self, bytes: u64, component: u64) -> u64 {
        match self.aligned_vectors {
            true => bytes.next_power_of_two(),
            false => component,
        }
    }
}

/// How many rows or columns a matrix stores whole, and how many components each of them has.
fn lines_of(rows: u8, cols: u8, major: Major) -> (u64, u64) {
    match major {
        Major::Row => (rows as u64, cols as u64),
        Major::Column => (cols as u64, rows as u64),
    }
}

/// The places of all types and fields in one style.
pub(crate) struct Layout {
    style: Style,
    pub types: Table<TypeId, TypeInfo>,
    pub fields: Table<StructId, List<Place>>,
}

impl Layout {
    /// The bytes of a number.
    pub fn size_of(&self, s: Scalar) -> u64 {
        self.style.size_of(s)
    }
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

#[derive(Clone, Debug, Default)]
pub struct FuncInfo {
    /// The first slot of each value in the frame.
    pub regs: Table<ValueId, u32>,
    pub reg_slots: u64,
    /// The first slot of each `var` in the memory of the call.
    pub vars: Table<InstId, u32>,
    pub var_slots: u64,
    /// Where the variables lie whose addresses go elsewhere, in the bytes of the call for one thread.
    pub exposed: Map<InstId, u64>,
    pub exposed_bytes: u64,
    /// The reads and stores of copies that the program did not ask for.
    pub moves: Table<InstId, bool>,
}

/// A module with everything that running it needs. It can run any number of times.
pub struct Program<'a, P: Expanded> {
    pub(crate) module: &'a Module<P>,
    pub(crate) names: &'a Names,
    pub(crate) own: Layout,
    pub(crate) funcs: Table<FuncId, FuncInfo>,
    /// The components of types that are read, written or left undefined.
    pub(crate) leaves: Map<TypeId, List<Leaf>>,
    /// The same for what is read from raw buffers and written there.
    raw_leaves: Map<TypeId, List<Leaf>>,
    /// The first slot of each constant that is an operand, and the components of all of them.
    pub(crate) const_slots: Table<ConstId, u32>,
    pub(crate) const_data: List<u64>,
    /// The first slot of each global in the memory that its kind has.
    pub(crate) global_slots: Table<GlobalId, u64>,
    /// First contents of the memory that each thread has for itself, and whether each slot is defined.
    pub(crate) private: List<(u64, bool)>,
    pub(crate) shared: List<(u64, bool)>,
    pub(crate) tables: List<(u64, bool)>,
    /// What lies in bytes because its address goes elsewhere.
    exposed: Exposed,
    /// Where each such global lies in the bytes of its kind.
    global_bytes: Map<GlobalId, u64>,
    /// First contents of the bytes that each thread, each group and the module have.
    pub(crate) own_bytes: Bytes,
    pub(crate) shared_bytes: Bytes,
    pub(crate) table_bytes: Bytes,
    /// The constants that are addresses in the bytes of a thread: the slot of the pointer, and the place.
    pub(crate) own_addresses: List<(usize, u64)>,
}

/// The components of the scalar types, in the order of [`Scalar::ALL`].
const SCALARS: [[Leaf; 1]; 12] = {
    let mut all = [[Leaf {
        kind: Kind::Handle,
        offset: 0,
    }]; 12];
    let mut i = 0;
    while i < 12 {
        all[i][0].kind = Kind::Scalar(Scalar::ALL[i]);
        i += 1;
    }
    all
};

const WIDE_BOOL: [Leaf; 1] = [Leaf {
    kind: Kind::WideBool,
    offset: 0,
}];

fn round_up(n: u64, align: u64) -> u64 {
    n.div_ceil(align.max(1)).saturating_mul(align.max(1))
}

/// The value of variables that nothing was stored in. It is the same everywhere and easy to recognise.
pub fn undefined(kind: Kind) -> u64 {
    match kind {
        Kind::Scalar(s) => s.wrap(0xcdcd_cdcd_cdcd_cdcd),
        Kind::WideBool => 1,
        _ => 0,
    }
}

/// What an array without a length consists of.
fn elements_of(t: Type) -> Option<TypeId> {
    match t {
        Type::RuntimeArray { elem, .. } => Some(elem),
        _ => None,
    }
}

/// The layout of one type, unless the type states its own. `None` while a part of it is not known yet.
fn type_info(
    t: Type,
    style: Style,
    together: Together,
    structs: &Structs,
    types: &Table<TypeId, Option<TypeInfo>>,
    fields: &mut Table<StructId, List<Place>>,
) -> Option<TypeInfo> {
    let info = |slots: u64, size: u64, align: u64| {
        Some(TypeInfo {
            slots,
            size,
            align,
            handles: false,
        })
    };
    let handle = |size: u64| {
        Some(TypeInfo {
            slots: 1,
            size,
            align: 8,
            handles: true,
        })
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
            let slots = (rows as u64 * cols as u64).div_ceil(together.of(scope));
            let component = style.size_of(scalar);
            info(slots, slots.saturating_mul(component), component)
        }
        Type::TensorLayout { .. } | Type::TensorView { .. } => {
            let slots = tensor::slots_of(t)?;
            info(slots, slots * 8, 8)
        }
        Type::Scalar(_) | Type::Vector(..) | Type::Matrix { .. } => {
            let component = style.size_of(t.scalar()?);
            let (lines, width) = match t {
                Type::Matrix {
                    rows, cols, major, ..
                } => lines_of(rows, cols, major),
                t => (1, t.width()? as u64),
            };
            let line = width * component;
            let align = style.align_of(line, component);
            let size = match t {
                Type::Matrix { .. } => lines * round_up(line, align),
                _ => line,
            };
            info(lines * width, size, align)
        }
        Type::CoopVec { scalar, len } => {
            let component = style.size_of(scalar);
            info(len as u64, len as u64 * component, component)
        }
        Type::Array { elem, len, stride } => {
            let e = types[elem]?;
            let len = len as u64;
            let whole = e.distance(stride).saturating_mul(len);
            // Without padding, what follows the array may start right behind its last element.
            let gap = match style.pads_structs || stride > 0 || len == 0 {
                true => 0,
                false => e.distance(stride) - e.size,
            };
            Some(TypeInfo {
                slots: e.slots.saturating_mul(len),
                size: whole - gap,
                ..e
            })
        }
        Type::RuntimeArray { elem, .. } => info(1, 0, types[elem]?.align),
        Type::Struct(s) => {
            let def = &structs[s];
            let mut places = List::new();
            let mut at = TypeInfo {
                slots: 0,
                size: 0,
                align: 1,
                handles: false,
            };
            for f in &def.fields {
                let i = types[f.ty]?;
                let offset = f.offset.map_or(round_up(at.size, i.align), |o| o as u64);
                places.push(Place {
                    slot: at.slots,
                    offset,
                });
                at.slots = at.slots.saturating_add(i.slots);
                at.size = offset.saturating_add(i.size);
                at.align = at.align.max(i.align);
            }
            match def.memory {
                Some(m) => (at.size, at.align) = (m.size as u64, m.align as u64),
                None if style.pads_structs => at.size = round_up(at.size, at.align),
                None => {}
            }
            fields[s] = places;
            Some(at)
        }
        Type::Ptr { .. } => info(2, 8, 8),
        Type::RayQuery { .. } => info(rays::SLOTS as u64, rays::SLOTS as u64 * 8, 8),
        // The sizes are those of the C++ types with which upstream passes these resources.
        Type::StructuredBuffer { .. } | Type::ByteBuffer { .. } => handle(16),
        _ => handle(8),
    }
}

/// Places all types. They may refer to later ones, so this repeats until nothing is missing.
fn layout<P: Expanded>(m: &Module<P>, style: Style, together: Together) -> Result<Layout, Fault> {
    let mut fields: Table<StructId, List<Place>> = Table::new();
    fields.resize(m.structs.len(), List::new());
    let mut found: Table<TypeId, Option<TypeInfo>> = Table::new();
    found.resize(m.types.len(), None);
    loop {
        let mut progress = false;
        for (id, t) in m.types.iter() {
            if found[id].is_none() {
                found[id] = type_info(t, style, together, &m.structs, &found, &mut fields);
                progress |= found[id].is_some();
            }
        }
        if let Some(types) = found.iter().map(|(_, t)| *t).collect() {
            return Ok(Layout {
                style,
                types,
                fields,
            });
        }
        if !progress {
            return Err(internal(Span::NONE, "a type contains itself").into());
        }
    }
}

impl<'a, P: Expanded> Program<'a, P> {
    /// Prepares a module. It fails when the module breaks the rules of the IR or needs too much memory.
    pub fn new(module: &'a Module<P>, names: &'a Names) -> Result<Self, Fault> {
        Program::with_raw_rules(module, names, Rules::Scalar)
    }
    /// Prepares a module whose types lie in raw buffers as [`Rules::Std430`] or [`Rules::Scalar`] says.
    pub fn with_raw_rules(
        module: &'a Module<P>,
        names: &'a Names,
        raw: Rules,
    ) -> Result<Self, Fault> {
        Program::for_waves(module, names, raw, Options::default().wave)
    }
    /// Prepares a module for runs in which a wave has at least so many threads. Only cooperative matrices need to know this.
    pub fn for_waves(
        module: &'a Module<P>,
        names: &'a Names,
        raw: Rules,
        wave: u32,
    ) -> Result<Self, Fault> {
        if let Some(problem) = verify(module, names).first() {
            return Err(internal(Span::NONE, problem.clone()).into());
        }
        let together = Together::find(module, wave);
        let mut p = Program {
            module,
            names,
            own: layout(module, Style::C, together)?,
            funcs: Table::new(),
            leaves: Map::new(),
            raw_leaves: Map::new(),
            const_slots: Table::new(),
            const_data: List::new(),
            global_slots: Table::new(),
            private: List::new(),
            shared: List::new(),
            tables: List::new(),
            exposed: Exposed::find(module),
            global_bytes: Map::new(),
            own_bytes: Bytes::default(),
            shared_bytes: Bytes::default(),
            table_bytes: Bytes::default(),
            own_addresses: List::new(),
        };
        p.place_raw(Style::of_raw(raw), together)?;
        p.place_globals()?;
        p.place_constants()?;
        for (id, f) in module.funcs.iter() {
            let info = p.place_values(id, f)?;
            p.funcs.push(info);
        }
        Ok(p)
    }

    /// Finds the components of everything that raw buffers hold.
    fn place_raw(&mut self, style: Style, together: Together) -> Result<(), Fault> {
        let mut found: Option<Layout> = None;
        for (_, f) in self.module.funcs.iter() {
            for (id, i) in f.body.insts.iter() {
                let ty = match i.op {
                    Op::ByteLoad => Some(f.body.values[i.results.at(0)]),
                    Op::ByteStore => self.type_id_of(&f.body, f.body.args(id)[2]),
                    _ => None,
                };
                let Some(ty) = ty.filter(|t| !self.raw_leaves.contains_key(t)) else {
                    continue;
                };
                let layout = match &found {
                    Some(l) => l,
                    None => found.insert(layout(self.module, style, together)?),
                };
                if layout.types[ty].slots > MAX_SLOTS {
                    return Err(self.too_large("a value", f.span).into());
                }
                let leaves = self.flatten(ty, layout);
                self.raw_leaves.insert(ty, leaves);
            }
        }
        Ok(())
    }

    /// How many numbers of a cooperative matrix a thread has room for.
    pub(crate) fn room_of(&self, t: Type) -> u64 {
        let id = self.module.types.find(&t);
        id.map_or(0, |t| self.own.types[t].slots)
    }
    /// Whether all threads of a group have some value together, so that none of them can run ahead.
    pub(crate) fn joins_groups(&self) -> bool {
        let mut all = self.module.types.iter();
        all.any(|(_, t)| {
            matches!(
                t,
                Type::CoopMat {
                    scope: Scope::Workgroup,
                    ..
                }
            )
        })
    }

    fn too_large(&self, what: &str, span: Span) -> Diag {
        crate::limit(span, text!("{what} is too large to run")).help(text!(
            "at most {MAX_SLOTS} numbers fit; make its arrays smaller"
        ))
    }

    /// The components of a type in the order of its slots.
    fn flatten(&self, ty: TypeId, layout: &Layout) -> List<Leaf> {
        let Layout {
            style,
            types,
            fields,
        } = layout;
        let kind_of = |s| match s {
            Scalar::Bool if style.wide_bool => Kind::WideBool,
            s => Kind::Scalar(s),
        };
        let mut out = List::new();
        let mut open = List::from([(ty, 0u64)]);
        // The depth of the stack is that of the type, not of the machine's own stack.
        while let Some((ty, at)) = open.pop() {
            let info = &types[ty];
            if info.slots == 0 {
                // An array of empty structs can be longer than anything that the limit on slots allows.
                continue;
            }
            match self.module.types.get(ty) {
                Type::Struct(s) => {
                    let of_struct = &self.module.structs[s].fields;
                    for (f, p) in of_struct.iter().zip(&fields[s]).rev() {
                        open.push((f.ty, at + p.offset));
                    }
                }
                Type::Array { elem, len, stride } => {
                    let stride = types[elem].distance(stride);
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
                    let (lines, _) = lines_of(rows, cols, major);
                    let distance = info.size / lines;
                    for i in 0..rows as u64 * cols as u64 {
                        let (row, col) = (i / cols as u64, i % cols as u64);
                        let (line, k) = match major {
                            Major::Row => (row, col),
                            Major::Column => (col, row),
                        };
                        out.push(Leaf {
                            kind: kind_of(scalar),
                            offset: at + line * distance + k * style.size_of(scalar),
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
                Type::RayQuery { .. } => {
                    for i in 0..info.slots {
                        out.push(Leaf {
                            kind: Kind::Query,
                            offset: at + i * 8,
                        });
                    }
                }
                t => {
                    let kind = t.scalar().map_or(Kind::Handle, kind_of);
                    for i in 0..info.slots {
                        out.push(Leaf {
                            kind,
                            offset: at + i * (info.size / info.slots),
                        });
                    }
                }
            }
        }
        out
    }

    fn need_leaves(&mut self, ty: TypeId, span: Span) -> Result<(), Fault> {
        if self.own.types[ty].slots > MAX_SLOTS {
            return Err(self.too_large("a value", span).into());
        }
        if !self.leaves.contains_key(&ty) {
            let leaves = self.flatten(ty, &self.own);
            self.leaves.insert(ty, leaves);
        }
        Ok(())
    }

    /// The components of an operand that is stored in a raw buffer.
    pub(crate) fn raw_leaves_of(&self, body: &Body<P>, v: Val) -> &[Leaf] {
        match (self.type_id_of(body, v), self.type_of(body, v)) {
            (Some(t), _) => self.raw_leaves(t),
            (None, Type::Scalar(Scalar::Bool)) => &WIDE_BOOL,
            (None, Type::Scalar(s)) => &SCALARS[s as usize],
            _ => &[],
        }
    }
    pub(crate) fn raw_leaves(&self, ty: TypeId) -> &[Leaf] {
        self.raw_leaves.get(&ty).map_or(&[], |l| &l[..])
    }
    pub(crate) fn leaves(&self, ty: TypeId) -> &[Leaf] {
        self.leaves.get(&ty).map_or(&[], |l| &l[..])
    }

    fn place_globals(&mut self) -> Result<(), Fault> {
        let m = self.module;
        // Constants can hold addresses of globals, so all places are given out before any constant is read.
        let mut next = [0u64; 3];
        let memory = |kind| match kind {
            GlobalKind::Shared => 1,
            GlobalKind::Const => 2,
            _ => 0,
        };
        let mut next_byte = [0u64; 3];
        for (id, g) in m.globals.iter() {
            // What a stage receives and gives has slots, because the host reads and writes it there.
            let has_bytes = self.exposed.has_global(id)
                && matches!(
                    g.kind,
                    GlobalKind::Static | GlobalKind::Shared | GlobalKind::Const
                );
            let slots = match g.kind {
                GlobalKind::Param => 0,
                _ if has_bytes => 0,
                _ => self.own.types[g.ty].slots,
            };
            if has_bytes {
                let at = &mut next_byte[memory(g.kind)];
                self.global_bytes.insert(id, *at);
                *at = self.after(*at, g.ty, g.span)?;
            }
            let at = &mut next[memory(g.kind)];
            self.global_slots.push(*at);
            *at = at.saturating_add(slots);
            if *at > MAX_SLOTS {
                return Err(self.too_large("a global", g.span).into());
            }
        }
        for (id, g) in m.globals.iter() {
            if g.kind == GlobalKind::Param {
                continue;
            }
            self.need_leaves(g.ty, g.span)?;
            let first: List<(u64, bool)> = match g.init {
                Some(c) => self
                    .constant(c, false)?
                    .iter()
                    .map(|&v| (v, true))
                    .collect(),
                None => self
                    .leaves(g.ty)
                    .iter()
                    .map(|l| (undefined(l.kind), false))
                    .collect(),
            };
            if let Some(&at) = self.global_bytes.get(&id) {
                let bytes = match memory(g.kind) {
                    1 => &mut self.shared_bytes,
                    2 => &mut self.table_bytes,
                    _ => &mut self.own_bytes,
                };
                bytes.resize(next_byte[memory(g.kind)] as usize);
                let leaves = self.leaves.get(&g.ty).map_or(&[][..], |l| &l[..]);
                bytes.put(at, leaves, first.into_iter());
                continue;
            }
            match memory(g.kind) {
                1 => self.shared.extend(first),
                2 => self.tables.extend(first),
                _ => self.private.extend(first),
            }
        }
        Ok(())
    }

    /// Where the next variable starts behind one at `at`, in memory whose addresses a program can keep.
    fn after(&self, at: u64, ty: TypeId, span: Span) -> Result<u64, Fault> {
        let info = &self.own.types[ty];
        let next = round_up(at.saturating_add(info.size), regions::ALIGN);
        if info.slots > MAX_SLOTS || next > MAX_SLOTS * 8 {
            return Err(self.too_large("a variable", span).into());
        }
        Ok(next)
    }

    /// The address of a global, as the two halves of a pointer.
    fn global_address(&self, g: GlobalId) -> [u64; 2] {
        if let Some(&at) = self.global_bytes.get(&g) {
            return match self.module.globals[g].kind {
                GlobalKind::Shared => regions::in_shared(at),
                GlobalKind::Const => regions::in_tables(at),
                // Each thread has its own, so the address is filled in when the threads exist.
                _ => regions::on_stack(0, at),
            }
            .words();
        }
        let slot = self.global_slots[g];
        match self.module.globals[g].kind {
            GlobalKind::Param => Pointer::new(Tag::Param, g.0, 0),
            GlobalKind::Shared => Pointer::new(Tag::Shared, 0, slot),
            GlobalKind::Const => Pointer::new(Tag::Table, 0, slot),
            _ => Pointer::new(Tag::Local, 0, slot),
        }
        .words()
    }

    /// The components of a constant, which is an operand of an instruction or the first value of a global.
    fn constant(&mut self, c: ConstId, is_operand: bool) -> Result<List<u64>, Fault> {
        let mut out = List::new();
        let is_operand = is_operand && matches!(self.module.consts.get(c), Const::Global(_));
        let mut open = List::from([c]);
        while let Some(c) = open.pop() {
            match self.module.consts.get(c) {
                Const::Scalar(_, bits) => out.push(*bits),
                Const::Composite(t, _) if self.own.types[*t].slots == 0 => {}
                Const::Composite(_, items) => open.extend(items.iter().rev().copied()),
                Const::Zero(t) => {
                    let slots = self.own.types[*t].slots;
                    if slots > MAX_SLOTS {
                        return Err(self.too_large("a constant", Span::NONE).into());
                    }
                    out.resize(out.len() + slots as usize, 0);
                }
                Const::Undef(t) => {
                    self.need_leaves(*t, Span::NONE)?;
                    out.extend(self.leaves(*t).iter().map(|l| undefined(l.kind)));
                }
                Const::Global(g) => {
                    let g = *g;
                    let is_own = self.module.globals[g].kind == GlobalKind::Static
                        && self.global_bytes.contains_key(&g);
                    if is_own && !is_operand {
                        // The address differs between threads, and only operands are filled in for each of them.
                        let span = self.module.globals[g].span;
                        let what = "the address of a 'static' variable in a constant";
                        return Err(Diag::unsupported(span, what).into());
                    }
                    out.extend(self.global_address(g));
                }
                Const::String(name) => out.push(name.0 as u64),
                Const::Calc { .. } => {
                    let what = "a calculation with constants that `specialize` has to replace";
                    return Err(internal(Span::NONE, what).into());
                }
            }
            if out.len() as u64 > MAX_SLOTS {
                return Err(self.too_large("a constant", Span::NONE).into());
            }
        }
        Ok(out)
    }

    fn place_constants(&mut self) -> Result<(), Fault> {
        let m = self.module;
        self.const_slots.resize(m.consts.len(), u32::MAX);
        for (_, f) in m.funcs.iter() {
            for v in f.body.args.as_slice() {
                let Some(c) = v.as_const::<ConstId>() else {
                    continue;
                };
                if self.const_slots[c] == u32::MAX {
                    let mut data = self.constant(c, true)?;
                    let first = self.const_data.len();
                    self.const_slots[c] = first as u32;
                    if let Const::Global(g) = m.consts.get(c)
                        && let Some(&at) = self.global_bytes.get(g)
                        && m.globals[*g].kind == GlobalKind::Static
                    {
                        self.own_addresses.push((first, at));
                    }
                    self.const_data.append(&mut data);
                }
            }
        }
        if self.const_data.len() as u64 > MAX_SLOTS {
            return Err(self
                .too_large("the constants of the module", Span::NONE)
                .into());
        }
        Ok(())
    }

    fn place_values(&mut self, func: FuncId, f: &Func<P>) -> Result<FuncInfo, Fault> {
        let body = &f.body;
        let mut info = FuncInfo {
            moves: moves::find(body),
            ..FuncInfo::default()
        };
        for (_, ty) in body.values.iter() {
            info.regs.push(info.reg_slots as u32);
            info.reg_slots = info.reg_slots.saturating_add(self.own.types[*ty].slots);
            if info.reg_slots > MAX_SLOTS {
                return Err(self.too_large("a function", f.span).into());
            }
        }
        for (p, v) in f.params.iter().zip(body.params().iter()) {
            if let Some(ty) = self.pointee(body.values[v]).filter(|_| p.mode != Mode::In) {
                self.need_leaves(ty, f.span)?;
            }
        }
        let types = &self.module.types;
        for (id, i) in body.insts.iter() {
            info.vars.push(info.var_slots as u32);
            let memory = match i.op {
                Op::Var => self.pointee(body.values[body.insts[id].results.at(0)]),
                Op::Load | Op::ByteLoad | Op::BufConsume => Some(body.values[i.results.at(0)]),
                Op::Store | Op::StoreSwizzle | Op::Atomic | Op::RayQuery | Op::RayQueryGet => {
                    self.pointee_of(body, body.args(id)[0])
                }
                Op::ByteStore => self.type_id_of(body, body.args(id)[2]),
                Op::ElemPtr => {
                    let to = self.pointee_of(body, body.args(id)[0]);
                    to.filter(|&t| elements_of(types.get(t)).is_some())
                }
                Op::Elem => elements_of(self.type_of(body, body.args(id)[0])),
                Op::Cast => elements_of(types.get(body.values[i.results.at(0)])),
                Op::BufAppend => match self.type_of(body, body.args(id)[0]) {
                    Type::StructuredBuffer { elem, .. } => Some(elem),
                    _ => None,
                },
                _ => None,
            };
            if let Some(ty) = memory {
                self.need_leaves(ty, f.span)?;
                if i.op == Op::Var && self.exposed.has_var(func, id) {
                    info.exposed.insert(id, info.exposed_bytes);
                    info.exposed_bytes = self.after(info.exposed_bytes, ty, f.span)?;
                } else if i.op == Op::Var {
                    info.var_slots = info.var_slots.saturating_add(self.own.types[ty].slots);
                }
            }
            if info.var_slots > MAX_SLOTS {
                return Err(self.too_large("the variables of a function", f.span).into());
            }
        }
        Ok(info)
    }

    fn pointee(&self, ty: TypeId) -> Option<TypeId> {
        match self.module.types.get(ty) {
            Type::Ptr { to, .. } => Some(to),
            _ => None,
        }
    }

    /// The type that an operand points to.
    pub(crate) fn pointee_of(&self, body: &Body<P>, v: Val) -> Option<TypeId> {
        match self.type_of(body, v) {
            Type::Ptr { to, .. } => Some(to),
            _ => None,
        }
    }

    /// The components of what an operand points to.
    pub(crate) fn pointee_leaves(&self, body: &Body<P>, v: Val) -> &[Leaf] {
        self.pointee_of(body, v).map_or(&[], |t| self.leaves(t))
    }

    /// The type of an operand. It works for constants too, whose types need not be in the table of the module.
    pub(crate) fn type_of(&self, body: &Body<P>, v: Val) -> Type {
        let types = &self.module.types;
        match v.operand::<ConstId>() {
            Operand::Value(v) => types.get(body.values[v]),
            Operand::Const(c) => match self.module.consts.get(c) {
                Const::Scalar(s, _) => Type::Scalar(*s),
                Const::Composite(t, _)
                | Const::Zero(t)
                | Const::Undef(t)
                | Const::Calc { ty: t, .. } => types.get(*t),
                Const::Global(g) => {
                    let g = &self.module.globals[*g];
                    Type::Ptr {
                        to: g.ty,
                        space: g.space,
                    }
                }
                Const::String(_) => Type::String,
            },
        }
    }

    /// The type of an operand by its number, which constants of a scalar type do not have.
    fn type_id_of(&self, body: &Body<P>, v: Val) -> Option<TypeId> {
        match v.operand::<ConstId>() {
            Operand::Value(v) => Some(body.values[v]),
            Operand::Const(c) => match self.module.consts.get(c) {
                Const::Composite(t, _) | Const::Zero(t) | Const::Undef(t) => Some(*t),
                _ => None,
            },
        }
    }

    /// How many components an operand has.
    pub(crate) fn slots_of(&self, body: &Body<P>, v: Val) -> usize {
        let slots = match v.operand::<ConstId>() {
            Operand::Value(v) => self.own.types[body.values[v]].slots,
            Operand::Const(c) => match self.module.consts.get(c) {
                Const::Composite(t, _) | Const::Zero(t) | Const::Undef(t) => {
                    self.own.types[*t].slots
                }
                Const::Global(_) => 2,
                Const::Scalar(..) | Const::String(_) | Const::Calc { .. } => 1,
            },
        };
        slots as usize
    }

    /// The distance between the elements of a structured buffer.
    ///
    /// Structs and arrays that describe memory state their size. Only a bare scalar or vector depends on the rules of the buffer.
    /// Where the array without a length starts in a storage block, and how far its elements are apart.
    pub(crate) fn open_array(&self, block: Type) -> Option<(u64, u64)> {
        let field = self.module.open_member(block)? as usize;
        let Type::StructuredBuffer { elem, .. } = block else {
            return None;
        };
        let Type::Struct(s) = self.module.types.get(elem) else {
            return None;
        };
        let ty = self.module.structs[s].fields[field].ty;
        let Type::RuntimeArray { elem, stride } = self.module.types.get(ty) else {
            return None;
        };
        let distance = self.own.types[elem].distance(stride);
        Some((self.own.fields[s][field].offset, distance.max(1)))
    }
    pub(crate) fn element_stride(&self, elem: TypeId, rules: Rules) -> u64 {
        let info = self.own.types[elem];
        let wide = matches!(
            rules,
            Rules::Std140 | Rules::Std430 | Rules::Metal | Rules::Wgsl
        );
        match self.module.types.get(elem) {
            Type::Vector(_, 3) if wide => info.align * 4,
            Type::Scalar(_) | Type::Vector(..) if rules == Rules::Std140 => round_up(info.size, 16),
            _ => info.step(),
        }
        .max(1)
    }

    pub fn entry(&self, name: &str) -> Option<EntryId> {
        let name = self.names.lookup(name)?;
        let mut all = self.module.entries.iter();
        all.find(|(_, e)| e.name == name).map(|(id, _)| id)
    }

    /// The parameter with this name.
    pub fn param(&self, name: &str) -> Option<GlobalId> {
        let name = self.names.lookup(name)?;
        let mut all = self.module.globals.iter();
        all.find(|(_, g)| g.name == name && g.kind == GlobalKind::Param)
            .map(|(id, _)| id)
    }

    /// The functions that an entry point can reach.
    pub(crate) fn reachable(&self, entry: EntryId) -> List<FuncId> {
        let first = self.module.entries[entry].func;
        let mut seen: Table<FuncId, bool> = Table::new();
        seen.resize(self.module.funcs.len(), false);
        seen[first] = true;
        let mut found = List::from([first]);
        let mut at = 0;
        while at < found.len() {
            for (_, i) in self.module.funcs[found[at]].body.insts.iter() {
                let callee = FuncId::new(i.data as usize);
                if i.op == Op::Call && !seen[callee] {
                    seen[callee] = true;
                    found.push(callee);
                }
            }
            at += 1;
        }
        found
    }
}
