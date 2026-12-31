//! What is known about a module before it runs: sizes of types, places of values, and constants.

use crate::division::Division;
use crate::exposed::Exposed;
use crate::layout::{Kind, Layout, Leaf, Memory, Together, elements_of};
use crate::memory::{Pointer, Tag};
use crate::moves;
use crate::regions::{self, Bytes};
use crate::{Fault, MAX_SLOTS, Options, internal};
use slag_base::{Diag, Id, List, Map, Name, Names, Span, Table, text};
use slag_ir::*;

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

/// The numbers of the layouts behind an address, for memory of the host and for that of the program itself.
///
/// They differ only when the type of the address names no layout.
#[derive(Clone, Copy)]
pub(crate) struct Behind {
    layout: u8,
    own: u8,
}

/// A module with everything that running it needs. It can run any number of times.
pub struct Program<'a, P: Expanded> {
    pub(crate) module: &'a Module<P>,
    pub(crate) names: &'a Names,
    /// How types lie in the memory of the program itself.
    pub(crate) own: Layout,
    pub(crate) memory: Memory,
    pub(crate) division: Division,
    /// How they lie where other rules hold. Pointers count these from 1, and 0 stands for the memory of the program itself.
    others: List<Layout>,
    /// The number for what is behind an address.
    behind: u8,
    pub(crate) funcs: Table<FuncId, FuncInfo>,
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
    pub(crate) texts: Bytes,
    /// Where each text starts.
    text_places: Map<Name, u64>,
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

impl<'a, P: Expanded> Program<'a, P> {
    /// Prepares a module. It fails when the module breaks the rules of the IR or needs too much memory.
    pub fn new(module: &'a Module<P>, names: &'a Names) -> Result<Self, Fault> {
        Program::with_memory(module, names, Memory::default())
    }
    /// Prepares a module that shares memory with the host by these rules.
    pub fn with_memory(
        module: &'a Module<P>,
        names: &'a Names,
        memory: Memory,
    ) -> Result<Self, Fault> {
        let division = Division::new(module, Lang::Interp);
        Program::for_waves(module, names, memory, division, Options::default().wave)
    }
    /// Prepares a module for runs in which a wave has at least so many threads. Only cooperative matrices need to know this.
    pub fn for_waves(
        module: &'a Module<P>,
        names: &'a Names,
        memory: Memory,
        division: Division,
        wave: u32,
    ) -> Result<Self, Fault> {
        if let Some(problem) = verify(module, names).first() {
            return Err(internal(Span::NONE, problem.clone()).into());
        }
        let together = Together::find(module, wave);
        let mut p = Program {
            module,
            names,
            own: Layout::new(module, Rules::C, together)?,
            memory,
            division,
            others: List::new(),
            behind: 0,
            funcs: Table::new(),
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
            texts: Bytes::default(),
            text_places: Map::new(),
            own_addresses: List::new(),
        };
        p.place_types(together)?;
        p.place_globals()?;
        p.place_constants()?;
        for (id, f) in module.funcs.iter() {
            let info = p.place_values(id, f)?;
            p.funcs.push(info);
        }
        Ok(p)
    }

    /// Places the types under all rules that hold somewhere in the memory of the host.
    fn place_types(&mut self, together: Together) -> Result<(), Fault> {
        let m = self.module;
        let of = self.memory;
        let mut wanted = List::from([of.constants, of.elements, of.pointees]);
        for (_, t) in m.types.iter() {
            match t {
                Type::StructuredBuffer { rules, .. } | Type::ConstantBuffer { rules, .. } => {
                    wanted.push(rules)
                }
                Type::Ptr { space, .. } => wanted.push(space.rules()),
                _ => {}
            }
        }
        let is_raw = |op| {
            matches!(
                op,
                Op::ByteLoad | Op::BufLoadStatus | Op::ByteStore | Op::BytePtr
            )
        };
        let mut all = m.funcs.iter();
        if all.any(|(_, f)| f.body.insts.iter().any(|(_, i)| is_raw(i.op))) {
            wanted.push(of.raw);
        }
        for rules in wanted {
            let is_own = matches!(rules, Rules::Target | Rules::C);
            if !is_own && self.number_of(rules) == 0 {
                self.others.push(Layout::new(m, rules, together)?);
            }
        }
        self.behind = self.number_of(of.pointees);
        Ok(())
    }
    fn number_of(&self, rules: Rules) -> u8 {
        let found = self.others.iter().position(|l| l.rules == rules);
        found.map_or(0, |n| n as u8 + 1)
    }
    pub(crate) fn numbered(&self, layout: u8) -> &Layout {
        match layout {
            0 => &self.own,
            n => &self.others[n as usize - 1],
        }
    }
    /// The number of the layout inside of a buffer, or for a parameter that is data itself.
    pub(crate) fn inside(&self, t: Type) -> u8 {
        let (named, usual) = match t {
            Type::StructuredBuffer { rules, .. } => (rules, self.memory.elements),
            Type::ConstantBuffer { rules, .. } => (rules, self.memory.constants),
            Type::ByteBuffer { .. } => (Rules::Target, self.memory.raw),
            _ => (Rules::Target, self.memory.constants),
        };
        self.number_of(match named {
            Rules::Target => usual,
            named => named,
        })
    }
    /// The layout behind an address that has this type.
    #[inline]
    pub(crate) fn behind(&self, pointer: Type) -> Behind {
        match pointer {
            Type::Ptr { space, .. } if space.rules() != Rules::Target => {
                let layout = self.number_of(space.rules());
                Behind {
                    layout,
                    own: layout,
                }
            }
            _ => Behind {
                layout: self.behind,
                own: 0,
            },
        }
    }
    /// The number of the layout where a pointer points to. `behind` is that of its type.
    #[inline]
    pub(crate) fn layout_at(&self, p: Pointer, behind: Behind) -> u8 {
        match p.tag {
            Tag::Buffer | Tag::Param => p.layout,
            Tag::Device if regions::belongs_to_program(p) => behind.own,
            Tag::Device => behind.layout,
            _ => 0,
        }
    }
    /// The components of a type where a pointer points to. `own` are those in the memory of the program itself.
    #[inline]
    pub(crate) fn leaves_at<'b>(
        &'b self,
        p: Pointer,
        behind: Behind,
        ty: Option<TypeId>,
        own: &'b [Leaf],
    ) -> &'b [Leaf] {
        match (self.layout_at(p, behind), ty) {
            (0, _) | (_, None) => own,
            (n, Some(ty)) => self.numbered(n).leaves(ty),
        }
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

    fn need_leaves(&mut self, ty: TypeId, span: Span) -> Result<(), Fault> {
        if self.own.types[ty].slots > MAX_SLOTS {
            return Err(self.too_large("a value", span).into());
        }
        self.own.need_leaves(self.module, ty);
        Ok(())
    }
    /// The same for a type that is read or written through a pointer, which may lead to any memory.
    fn need_all_leaves(&mut self, ty: TypeId, span: Span) -> Result<(), Fault> {
        self.need_leaves(ty, span)?;
        for l in self.others.iter_mut() {
            l.need_leaves(self.module, ty);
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
        self.numbered(self.number_of(self.memory.raw)).leaves(ty)
    }
    pub(crate) fn leaves(&self, ty: TypeId) -> &[Leaf] {
        self.own.leaves(ty)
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
                let leaves = self.own.leaves(g.ty);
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
            GlobalKind::Param => {
                let layout = self.inside(self.module.types.get(self.module.globals[g].ty));
                Pointer::new(Tag::Param, g.0, 0).laid_out(layout)
            }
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
                        return Err(Diag::unsupported(
                            span,
                            what,
                            "take the address where it is used",
                        )
                        .into());
                    }
                    out.extend(self.global_address(g));
                }
                Const::String(name) => {
                    let (texts, text) = (&mut self.texts, self.names.get(*name));
                    let at = *self
                        .text_places
                        .get_or_insert_with(*name, || texts.push_text(text));
                    if texts.len() as u64 > MAX_SLOTS {
                        return Err(self.too_large("a text", Span::NONE).into());
                    }
                    out.push(regions::in_texts(at));
                }
                Const::Calc { .. } => {
                    let what = "a calculation with constants that 'specialize' has to replace";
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
                Op::Load | Op::ByteLoad | Op::BufConsume | Op::BufLoadStatus => {
                    Some(body.values[i.results.at(0)])
                }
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
                match i.op {
                    Op::Var => self.need_leaves(ty, f.span)?,
                    _ => self.need_all_leaves(ty, f.span)?,
                }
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

    /// Where the elements of a structured buffer start, and how far they are apart.
    ///
    /// In a storage block that ends with an array without a length, they are those of the array.
    pub(crate) fn elements_of(&self, buffer: Type) -> (u64, u64) {
        let Type::StructuredBuffer { elem, .. } = buffer else {
            return (0, 1);
        };
        let layout = self.numbered(self.inside(buffer));
        let in_block = || {
            let field = self.module.open_member(buffer)? as usize;
            let Type::Struct(s) = self.module.types.get(elem) else {
                return None;
            };
            let ty = self.module.structs[s].fields[field].ty;
            let Type::RuntimeArray { elem, stride } = self.module.types.get(ty) else {
                return None;
            };
            let distance = layout.types[elem].distance(stride);
            Some((layout.fields[s][field].offset, distance))
        };
        let (start, distance) = in_block().unwrap_or((0, layout.types[elem].step));
        (start, distance.max(1))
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
