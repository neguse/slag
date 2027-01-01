//! What is known about a module before it runs: sizes of types, places of values, and constants.

use crate::division::Division;
use crate::layout::{Kind, Leaf, Together, Values};
use crate::memory::{Pointer, Tag};
use crate::moves;
use crate::regions::{self, Bytes};
use crate::settled::settled;
use crate::shapes::{Behind, Memory, ShapeId, moved_type};
use crate::{Fault, MAX_SLOTS, Options, internal};
use slag_base::{Diag, Id, List, Map, Name, Names, Shared, Span, Table, text};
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

/// A module with everything that running it needs. It can run any number of times.
pub struct Program<'a, P: Expanded> {
    pub(crate) module: &'a Module<P>,
    pub(crate) names: &'a Names,
    /// What its values consist of.
    pub(crate) values: Values,
    /// Where they lie in memory that has bytes.
    pub(crate) memory: Shared<Memory>,
    pub(crate) division: Division,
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

fn round_up(n: u64, align: u64) -> u64 {
    n.div_ceil(align.max(1)).saturating_mul(align.max(1))
}

/// What variables hold that nothing was stored in, as a number and as a truth. It is the same everywhere and easy to recognise.
///
/// A build with the variable `SLAG_UNSET` has other contents. Results that differ between the two depend on something that the program does not set.
const UNSET: (u64, u64) = match option_env!("SLAG_UNSET") {
    None => (0xcdcd_cdcd_cdcd_cdcd, 1),
    Some(_) => (0x3f5a_4b5a_3f5a_4b5a, 0),
};

/// The value of variables that nothing was stored in.
pub fn undefined(kind: Kind) -> u64 {
    match kind {
        Kind::Scalar(s) => s.wrap(UNSET.0),
        Kind::WideBool => UNSET.1,
        _ => 0,
    }
}

impl<'a, P: Expanded> Program<'a, P> {
    /// Prepares a module. It fails when the module breaks the rules of the IR or needs too much memory.
    pub fn new(module: &'a Module<P>, names: &'a Names) -> Result<Self, Fault> {
        Program::with_memory(module, names, Shared::new(Memory::own(module)?))
    }
    /// Prepares a module that shares this memory with the host.
    pub fn with_memory(
        module: &'a Module<P>,
        names: &'a Names,
        memory: Shared<Memory>,
    ) -> Result<Self, Fault> {
        let division = Division::own(module);
        Program::for_waves(module, names, memory, division, Options::default().wave)
    }
    /// Prepares a module for runs in which a wave has at least so many threads. Only cooperative matrices need to know this.
    pub fn for_waves(
        module: &'a Module<P>,
        names: &'a Names,
        memory: Shared<Memory>,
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
            values: Values::new(module, together)?,
            memory,
            division,
            funcs: Table::new(),
            const_slots: Table::new(),
            const_data: List::new(),
            global_slots: Table::new(),
            private: List::new(),
            shared: List::new(),
            tables: List::new(),
            global_bytes: Map::new(),
            own_bytes: Bytes::default(),
            shared_bytes: Bytes::default(),
            table_bytes: Bytes::default(),
            texts: Bytes::default(),
            text_places: Map::new(),
            own_addresses: List::new(),
        };
        p.place_globals()?;
        p.place_constants()?;
        for (id, f) in module.funcs.iter() {
            let info = p.place_values(id, f)?;
            p.funcs.push(info);
        }
        Ok(p)
    }

    /// The components of a type where a pointer points to. `behind` is what the type of the pointer says about that place.
    #[inline]
    pub(crate) fn leaves_at<'b>(
        &'b self,
        p: Pointer,
        behind: Behind,
        values: &'b [Leaf],
    ) -> Result<&'b [Leaf], Fault> {
        if matches!(p.tag, Tag::Null | Tag::Local | Tag::Shared | Tag::Table) {
            return Ok(values);
        }
        self.alike(self.memory.leaves(self.memory.at(p, behind)), values)
    }
    /// The components in memory, if they are as many as those of the value. Others would be read into the wrong places.
    pub(crate) fn alike<'b>(
        &self,
        leaves: &'b [Leaf],
        values: &[Leaf],
    ) -> Result<&'b [Leaf], Fault> {
        match leaves.len() == values.len() {
            true => Ok(leaves),
            false => Err(internal(Span::NONE, "nothing says how a type lies in memory").into()),
        }
    }

    /// How many numbers of a cooperative matrix a thread has room for.
    pub(crate) fn room_of(&self, t: Type) -> u64 {
        let id = self.module.types.find(&t);
        id.map_or(0, |t| self.values.slots[t])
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
        if self.values.slots[ty] > MAX_SLOTS {
            return Err(self.too_large("a value", span).into());
        }
        self.values.need_leaves(self.module, ty);
        Ok(())
    }
    pub(crate) fn leaves(&self, ty: TypeId) -> &[Leaf] {
        self.values.leaves(ty)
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
            let has_bytes = self.memory.exposed.has_global(id)
                && matches!(
                    g.kind,
                    GlobalKind::Static | GlobalKind::Shared | GlobalKind::Const
                );
            let slots = match g.kind {
                GlobalKind::Param => 0,
                _ if has_bytes => 0,
                _ => self.values.slots[g.ty],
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
                let leaves = self.memory.leaves(self.memory.of_own(g.ty));
                let leaves = List::from(self.alike(leaves, self.values.leaves(g.ty))?);
                let bytes = match memory(g.kind) {
                    1 => &mut self.shared_bytes,
                    2 => &mut self.table_bytes,
                    _ => &mut self.own_bytes,
                };
                bytes.resize(next_byte[memory(g.kind)] as usize);
                bytes.put(at, &leaves, first.into_iter());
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
        let size = self.memory.size(self.memory.of_own(ty));
        let next = round_up(at.saturating_add(size), regions::ALIGN);
        if self.values.slots[ty] > MAX_SLOTS || next > MAX_SLOTS * 8 {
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
            GlobalKind::Param => Pointer::new(Tag::Param, g.0, 0).shaped(self.memory.param(g)),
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
                Const::Scalar(s, bits) => out.push(settled(*s, *bits)),
                Const::Composite(t, _) if self.values.slots[*t] == 0 => {}
                Const::Composite(_, items) => open.extend(items.iter().rev().copied()),
                Const::Zero(t) => {
                    let slots = self.values.slots[*t];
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
            info.reg_slots = info.reg_slots.saturating_add(self.values.slots[*ty]);
            if info.reg_slots > MAX_SLOTS {
                return Err(self.too_large("a function", f.span).into());
            }
        }
        for (p, v) in f.params.iter().zip(body.params().iter()) {
            if let Some(ty) = self.pointee(body.values[v]).filter(|_| p.mode != Mode::In) {
                self.need_leaves(ty, f.span)?;
            }
        }
        for (id, i) in body.insts.iter() {
            info.vars.push(info.var_slots as u32);
            let memory = moved_type(self.module, body, id);
            if let Some(ty) = memory {
                self.need_leaves(ty, f.span)?;
                if i.op == Op::Var && self.memory.exposed.has_var(func, id) {
                    info.exposed.insert(id, info.exposed_bytes);
                    info.exposed_bytes = self.after(info.exposed_bytes, ty, f.span)?;
                } else if i.op == Op::Var {
                    info.var_slots = info.var_slots.saturating_add(self.values.slots[ty]);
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
    pub(crate) fn type_id_of(&self, body: &Body<P>, v: Val) -> Option<TypeId> {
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
            Operand::Value(v) => self.values.slots[body.values[v]],
            Operand::Const(c) => match self.module.consts.get(c) {
                Const::Composite(t, _) | Const::Zero(t) | Const::Undef(t) => self.values.slots[*t],
                Const::Global(_) => 2,
                Const::Scalar(..) | Const::String(_) | Const::Calc { .. } => 1,
            },
        };
        slots as usize
    }

    /// Which member of a storage block is an array without a length, whose elements count as those of the buffer.
    pub(crate) fn open_member(&self, buffer: Type) -> Option<usize> {
        self.module.open_member(buffer).map(|k| k as usize)
    }
    /// Where the elements of a structured buffer start, and how far they are apart. `inside` is the shape of what is in it.
    pub(crate) fn elements_of(&self, inside: ShapeId, open: Option<usize>) -> (u64, u64) {
        let in_block = || {
            let array = self.memory.field(inside, open?)?;
            Some((array.bytes, self.memory.elements(array.shape)?.bytes))
        };
        let (start, distance) = in_block().unwrap_or((0, self.memory.step(inside)));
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
