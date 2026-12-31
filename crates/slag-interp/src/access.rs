//! Instructions that make pointers, and that read and write through them.

use crate::compute::{each, unsupported};
use crate::host::Handle;
use crate::layout::{Kind, Leaf, elements_of};
use crate::machine::{Code, Strand, World};
use crate::memory::{self, NULL, Pointer, Tag, slot_index};
use crate::program::Program;
use crate::regions;
use crate::shapes::{self, Behind, Place};
use crate::{Event, Fault, limit};
use slag_base::{List, Loc, Span};
use slag_ir::*;

/// The number of bytes of which a place in a raw buffer has to be a multiple.
/// The language asks for the size of the largest number there, but buffers of 4-byte words are all that some devices have.
fn alignment(leaves: &[Leaf]) -> u64 {
    let size = |l: &Leaf| match l.kind {
        Kind::Scalar(s) => u64::from(s.bits() / 8).clamp(1, 4),
        _ => 4,
    };
    leaves.iter().map(size).max().unwrap_or(1)
}

impl<P: Expanded> Program<'_, P> {
    /// The pointer to a part of a value.
    pub(crate) fn part(&self, p: Pointer, behind: Behind, t: Type, index: u64) -> Pointer {
        if p.tag == Tag::Null {
            return p;
        }
        let length = match t {
            Type::Array { len, .. } | Type::CoopVec { len, .. } => Some(len as u64),
            Type::Vector(_, n) => Some(n as u64),
            Type::Matrix { rows, .. } => Some(rows as u64),
            // The places behind the numbers of a thread are never read as numbers of the matrix.
            Type::CoopMat { .. } => Some(self.room_of(t)),
            _ => None,
        };
        if length.is_some_and(|n| index >= n) {
            return NULL;
        }
        if matches!(p.tag, Tag::Local | Tag::Shared | Tag::Table) {
            let far = |each: u64| match index.checked_mul(each) {
                Some(by) if p.offset.checked_add(by).is_some() => p.moved(by),
                _ => NULL,
            };
            return match t {
                Type::Struct(s) => p.moved(self.values.fields[s][index as usize]),
                Type::Array { elem, .. } => far(self.values.slots[elem]),
                Type::Matrix { cols, .. } => far(cols as u64),
                Type::Vector(..) | Type::CoopVec { .. } | Type::CoopMat { .. } => far(1),
                _ => NULL,
            };
        }
        let shape = self.memory.at(p, behind);
        let place = match t {
            Type::Struct(_) => self.memory.field(shape, index as usize),
            _ => self.memory.elements(shape).and_then(|e| {
                Some(Place {
                    bytes: e.bytes.checked_mul(index)?,
                    bound: e.bound.checked_mul(index)?,
                    shape: e.shape,
                })
            }),
        };
        match place {
            // An address must not come back to its start from behind.
            Some(e) if p.tag != Tag::Device || p.offset.checked_add(e.bytes).is_some() => {
                p.advanced(e.bytes, e.bound).shaped(e.shape)
            }
            _ => NULL,
        }
    }
}

impl<P: Expanded> World<'_, P> {
    /// Memory for an object. It is never given back, so a program that makes objects without end reaches the limit.
    fn allocate(&mut self, size: u64, loc: Loc) -> Result<Pointer, Fault> {
        let at = self.regions.heap.len() as u64;
        // Two objects are never the same one, even when they have no fields.
        let size = size.max(1).next_multiple_of(regions::ALIGN);
        let had = self.regions.heap.held() as u64;
        let end = at.saturating_add(size);
        // A list may grow to twice its length at once.
        if 2 * end > had {
            self.reserve((4 * end).saturating_sub(had))?;
        }
        self.meter.work(size as usize);
        if end > u32::MAX as u64 {
            return Err(limit(Span::at(loc, 0), "the objects of classes are too large").into());
        }
        self.regions.heap.resize(end as usize);
        Ok(regions::in_heap(at))
    }

    /// What it means that an access found nothing where a pointer points.
    fn outside(&self, p: Pointer, event: Event) -> Event {
        let missing = match p.tag {
            Tag::Buffer => self.host.buffer(Handle(p.index as u64)).is_none(),
            Tag::Param => self.host.param(GlobalId(p.index)).is_none(),
            _ => false,
        };
        if missing {
            Event::MissingResource
        } else {
            event
        }
    }

    /// How many elements a buffer has from this byte on.
    fn count(&self, h: Handle, start: u64, stride: u64) -> u64 {
        self.host
            .buffer(h)
            .map_or(0, |b| (b.bytes.len() as u64).saturating_sub(start) / stride)
    }
}

impl Strand {
    /// Reads the components of a value and says what is wrong with them. Those that lie outside are zero.
    pub fn load<P: Expanded>(
        &self,
        w: &World<P>,
        p: Pointer,
        leaves: &[Leaf],
        t: usize,
        mut put: impl FnMut(usize, u64),
    ) -> Option<Event> {
        let mut inside = true;
        let mut defined = leaves.iter().all(|l| l.kind == Kind::Query);
        match p.tag {
            Tag::Null => {
                inside = false;
                defined = true;
                (0..leaves.len()).for_each(|k| put(k, 0));
            }
            Tag::Local | Tag::Shared | Tag::Table => {
                let (memory, width, lane) = match p.tag {
                    Tag::Local => (&self.locals, self.width, t),
                    Tag::Shared => (&w.shared, 1, 0),
                    _ => (&w.tables, 1, 0),
                };
                for k in 0..leaves.len() {
                    let at = slot_index(p, k, width, lane);
                    inside &= at < memory.data.len();
                    defined |= memory.defined.get(at).copied().unwrap_or(false);
                    put(k, memory.data.get(at).copied().unwrap_or(0));
                }
            }
            Tag::Buffer | Tag::Param | Tag::Device => {
                defined |= w.regions.is_defined(p, leaves);
                let found = w.regions.bytes_at(w.host, p);
                for (k, leaf) in leaves.iter().enumerate() {
                    let array = || {
                        p.advanced(leaf.offset, leaf.bound as u64)
                            .shaped(leaf.shape)
                    };
                    let read = |kind| {
                        let (bytes, at) = found?;
                        memory::read(bytes, at.checked_add(leaf.offset)?, kind)
                    };
                    let value = match leaf.kind {
                        Kind::ArrayBase => found.map(|_| array().words()[0]),
                        Kind::ArrayOffset => found.map(|_| array().words()[1]),
                        // The upper half of the number of a buffer says what is in it, wherever the number goes from here.
                        Kind::Handle if leaf.shape != 0 => read(leaf.kind).map(|h| leaf.named(h)),
                        Kind::Bound => {
                            let h = w.host.bound_at(p, leaf.bound);
                            h.map(|h| {
                                if leaf.shape != 0 {
                                    leaf.named(h.0)
                                } else {
                                    h.0
                                }
                            })
                        }
                        kind => read(kind),
                    };
                    inside &= value.is_some();
                    put(k, value.unwrap_or(0));
                }
            }
        }
        if !inside {
            return Some(w.outside(p, Event::ReadOutside));
        }
        (!defined).then_some(Event::Undefined)
    }

    /// Writes the components of a value that lie inside. `value` gives a component, or nothing for those that stay as they are.
    pub fn store<P: Expanded>(
        &mut self,
        w: &mut World<P>,
        p: Pointer,
        leaves: &[Leaf],
        t: usize,
        loc: Loc,
        value: impl Fn(&Strand, usize) -> Option<u64>,
    ) {
        if self.helper[t] && p.tag != Tag::Local && !regions::is_own(p) {
            return;
        }
        w.meter.work(leaves.len());
        let mut inside = true;
        match p.tag {
            Tag::Local => {
                for k in 0..leaves.len() {
                    if let Some(v) = value(self, k) {
                        let at = slot_index(p, k, self.width, t);
                        inside &= self.locals.try_put(at, v, true);
                    }
                }
            }
            Tag::Shared => {
                for k in 0..leaves.len() {
                    if let Some(v) = value(self, k) {
                        inside &= w.shared.try_put(slot_index(p, k, 1, 0), v, true);
                    }
                }
            }
            Tag::Null | Tag::Table => inside = false,
            Tag::Buffer | Tag::Param | Tag::Device => {
                let host = &mut *w.host;
                match w.regions.bytes_at_mut(host, p) {
                    None => inside = false,
                    Some((bytes, at)) => {
                        for (k, leaf) in leaves.iter().enumerate() {
                            if let Some(v) = value(self, k) {
                                // Nobody else knows the shapes, so memory gets the number as the host gave it.
                                let v = if leaf.shape != 0 {
                                    v & u32::MAX as u64
                                } else {
                                    v
                                };
                                let at = at.checked_add(leaf.offset);
                                inside &=
                                    at.is_some_and(|at| memory::write(bytes, at, leaf.kind, v));
                            }
                        }
                    }
                }
                for (k, leaf) in leaves.iter().enumerate() {
                    if value(self, k).is_some() {
                        w.regions.define(p, *leaf, true);
                    }
                }
            }
        }
        if !inside {
            w.event(w.outside(p, Event::WriteOutside), loc);
        }
    }

    /// Notes that what a copy wrote has no content of the program.
    /// Memory of the host has no such note, so there it is an event.
    fn leave_undefined<P: Expanded>(
        &mut self,
        w: &mut World<P>,
        p: Pointer,
        leaves: &[Leaf],
        t: usize,
        loc: Loc,
        written: impl Fn(usize) -> bool,
    ) {
        let parts = (0..leaves.len()).filter(|&k| written(k));
        let (memory, width, lane) = match p.tag {
            Tag::Local => (&mut self.locals, self.width, t),
            Tag::Shared => (&mut w.shared, 1, 0),
            _ if regions::is_on_stack(p) => {
                parts.for_each(|k| w.regions.define(p, leaves[k], false));
                return;
            }
            _ => {
                w.event(Event::Undefined, loc);
                return;
            }
        };
        for k in parts {
            if let Some(d) = memory.defined.get_mut(slot_index(p, k, width, lane)) {
                *d = false;
            }
        }
    }

    /// Instructions on pointers and buffers.
    pub fn access<P: Expanded>(
        &mut self,
        w: &mut World<P>,
        c: Code<P>,
        id: InstId,
    ) -> Result<(), Fault> {
        let i = &c.body.insts[id];
        let args = c.body.args(id);
        let result = i.results.first();
        let out = result.map_or(0, |v| self.value_slot(c, v));
        let result = result.map(|v| c.body.values[v]);
        let first = args
            .first()
            .map_or(Type::Void, |&a| c.program.type_of(c.body, a));
        let arg = |k: usize| args.get(k).map_or(0, |&a| self.slot(c, a));
        let (a, b, d) = (arg(0), arg(1), arg(2));
        let pointee = match first {
            Type::Ptr { to, .. } => Some(to),
            _ => None,
        };
        let pointed = pointee.map_or(Type::Void, |t| c.program.module.types.get(t));
        let leaves = pointee.map_or(&[][..], |t| c.program.leaves(t));
        let memory = &*c.program.memory;
        let behind = memory.behind(first);
        let at = |p: Pointer| c.program.leaves_at(p, behind, leaves);
        let is_buffer = matches!(
            first,
            Type::StructuredBuffer { .. }
                | Type::ConstantBuffer { .. }
                | Type::ParameterBlock { .. }
        );
        let usual = match is_buffer {
            true => memory.of_buffer(&c.program.module.types, first),
            false => 0,
        };
        // A pointer into a buffer has to know what lies there. The handle says it, because equal types can lie in different ways.
        let inside = |h: u64| shapes::inside(h, usual);
        let into = |h: u64, by: u64| {
            let p = Pointer::new(Tag::Buffer, h as u32, 0).advanced(by, 0);
            p.shaped(inside(h))
        };
        let open = c.program.open_member(first);
        let elements = |h: u64| c.program.elements_of(inside(h), open);
        // The components of a type that has no pointer here, where a pointer into a buffer points to.
        let of_elements = |p: Pointer, t: TypeId| {
            let leaves = c.program.leaves(t);
            c.program.alike(memory.leaves(p.shape), leaves)
        };
        // Those of a type in a raw buffer.
        let of_raw = |t: TypeId| {
            let leaves = c.program.leaves(t);
            c.program.alike(memory.leaves(memory.of_raw(t)), leaves)
        };
        let moves = c.info.moves[id];
        match i.op {
            Op::Load if moves => each!(self, t, {
                let p = self.pointer(a, t);
                let problem = self.read_into(w, p, at(p)?, t, out);
                self.moved[t] |= problem != Some(Event::Undefined);
                if let Some(e) = problem.filter(|&e| e != Event::Undefined) {
                    w.event(e, i.loc);
                }
            }),
            Op::Load => each!(self, t, {
                let p = self.pointer(a, t);
                self.load_into(w, p, at(p)?, t, i.loc, out);
            }),
            Op::Store => each!(self, t, {
                let p = self.pointer(a, t);
                if leaves.iter().any(|l| l.kind == Kind::ArrayBase)
                    && !matches!(p.tag, Tag::Local | Tag::Shared)
                {
                    return Err(unsupported(i, "an array without a length in this memory"));
                }
                self.store(w, p, at(p)?, t, i.loc, |s, k| Some(s.get(b + k, t)));
                if moves && !core::mem::take(&mut self.moved[t]) {
                    self.leave_undefined(w, p, at(p)?, t, i.loc, |_| true);
                }
            }),
            Op::StoreSwizzle => {
                let mask: List<usize> = Swizzle(i.data).iter().map(|c| c as usize).collect();
                each!(self, t, {
                    let p = self.pointer(a, t);
                    self.store(w, p, at(p)?, t, i.loc, |s, k| {
                        let from = mask.iter().position(|&c| c == k)?;
                        Some(s.get(b + from, t))
                    });
                    if moves && !core::mem::take(&mut self.moved[t]) {
                        self.leave_undefined(w, p, at(p)?, t, i.loc, |k| mask.contains(&k));
                    }
                });
            }
            Op::FieldPtr => each!(self, t, {
                let p = c
                    .program
                    .part(self.pointer(a, t), behind, pointed, i.data as u64);
                self.set_pointer(out, t, p);
            }),
            Op::ElemPtr => each!(self, t, {
                let mut p = self.pointer(a, t);
                // A variable has only a pointer to the array.
                if matches!(pointed, Type::RuntimeArray { .. })
                    && matches!(p.tag, Tag::Local | Tag::Shared | Tag::Table)
                {
                    let mut words = [0; 2];
                    if let Some(e) = self.load(w, p, leaves, t, |k, v| words[k & 1] = v) {
                        w.event(e, i.loc);
                    }
                    p = Pointer::from_words(words[0], words[1]);
                }
                let p = c.program.part(p, behind, pointed, self.get(b, t));
                self.set_pointer(out, t, p);
            }),
            Op::Elem => {
                let Some(elem) = elements_of(first) else {
                    return Err(unsupported(i, "this array"));
                };
                let leaves = c.program.leaves(elem);
                each!(self, t, {
                    let p = self.pointer(a, t);
                    let p = c.program.part(p, behind, first, self.get(b, t));
                    let leaves = c.program.leaves_at(p, behind, leaves)?;
                    self.load_into(w, p, leaves, t, i.loc, out);
                });
            }
            Op::Cast => self.keep_elements(w, c, id)?,

            Op::Alloc => {
                let size = match result.map(|t| c.program.module.types.get(t)) {
                    Some(Type::Ptr { to, .. }) => memory.size(memory.of_own(to)),
                    _ => 0,
                };
                each!(self, t, {
                    let p = w.allocate(size, i.loc)?;
                    self.set_pointer(out, t, p);
                });
            }
            // A text is nothing but its address, but a pointer also says which memory it points into.
            Op::PtrToInt if first == Type::String => self.copy(a, out, 1),
            Op::PtrToInt => self.copy(a + 1, out, 1),
            Op::IntToPtr
                if result.is_some_and(|t| c.program.module.types.get(t) == Type::String) =>
            {
                self.copy(a, out, 1)
            }
            Op::IntToPtr => each!(self, t, {
                let p = Pointer::device(self.get(a, t));
                self.set_pointer(out, t, p);
            }),
            Op::PtrCast => {
                let is_vector = matches!(pointed, Type::Vector(_, 2..));
                each!(self, t, {
                    let p = self.pointer(a, t);
                    // The components of such a row are not neighbours, which no pointer of the language can say.
                    let found = regions::address_of(p)
                        .filter(|_| !is_vector || memory.is_dense(memory.at(p, behind)));
                    let Some(p) = found else {
                        return Err(unsupported(i, "the address of this place"));
                    };
                    self.set_pointer(out, t, p);
                });
            }
            Op::PtrOffset => {
                each!(self, t, {
                    let p = self.pointer(a, t);
                    let step = match (p.tag, pointee) {
                        (Tag::Local | Tag::Shared | Tag::Table, Some(t)) => {
                            c.program.values.slots[t]
                        }
                        _ => memory.step(memory.at(p, behind)),
                    };
                    let p = p.moved(self.get(b, t).wrapping_mul(step));
                    self.set_pointer(out, t, p);
                });
            }

            Op::ConstPtr => each!(self, t, {
                let p = into(self.get(a, t), 0);
                self.set_pointer(out, t, p);
            }),
            Op::BytePtr => {
                let to = match result.map(|t| c.program.module.types.get(t)) {
                    Some(Type::Ptr { to, .. }) => memory.of_raw(to),
                    _ => 0,
                };
                let align = alignment(memory.leaves(to));
                each!(self, t, {
                    let at = self.get(b, t);
                    if !at.is_multiple_of(align) {
                        w.event(Event::Undefined, i.loc);
                    }
                    let p = Pointer::new(Tag::Buffer, self.get(a, t) as u32, 0).advanced(at, 0);
                    self.set_pointer(out, t, p.shaped(to));
                });
            }
            Op::BufPtr => each!(self, t, {
                let (h, index) = (self.get(a, t), self.get(b, t));
                let p = match w.host.buffer(Handle(h)) {
                    // Kept as it is, so that the access can say that nothing is bound.
                    None => into(h, 0),
                    // The host may bind a buffer that ends inside of an element. What comes before the end is there.
                    Some(buffer) => match index.checked_mul(elements(h).1) {
                        Some(at) if at < buffer.bytes.len() as u64 => into(h, at),
                        _ => NULL,
                    },
                };
                self.set_pointer(out, t, p);
            }),
            Op::BufLen => each!(self, t, {
                let (start, stride) = elements(self.get(a, t));
                let h = Handle(self.get(a, t));
                if w.host.buffer(h).is_none() {
                    w.event(Event::MissingResource, i.loc);
                }
                let n = w.count(h, start, stride);
                self.set(out, t, n as u32 as u64);
            }),
            Op::BufStride => each!(self, t, {
                let stride = elements(self.get(a, t)).1;
                self.set(out, t, stride);
            }),
            Op::BufCount => each!(self, t, {
                let (old, new) = self.move_counter(w, self.get(a, t), i.data, t, i.loc);
                self.set(out, t, if i.data as i32 > 0 { old } else { new } as u64);
            }),
            Op::BufAppend => {
                let Type::StructuredBuffer { elem, .. } = first else {
                    return Err(unsupported(i, "this buffer"));
                };
                each!(self, t, {
                    if self.helper[t] {
                        continue;
                    }
                    let h = self.get(a, t);
                    let (old, _) = self.move_counter(w, h, 1, t, i.loc);
                    let p = into(h, old as u64 * elements(h).1);
                    let leaves = of_elements(p, elem)?;
                    self.store(w, p, leaves, t, i.loc, |s, k| Some(s.get(b + k, t)));
                });
            }
            Op::BufConsume => each!(self, t, {
                let h = self.get(a, t);
                let (_, new) = self.move_counter(w, h, u32::MAX, t, i.loc);
                let p = into(h, new as u64 * elements(h).1);
                let made = of_elements(p, c.body.values[i.results.at(0)])?;
                self.load_into(w, p, made, t, i.loc, out);
            }),
            Op::ByteLoad | Op::BufLoadStatus => {
                let is_raw = !matches!(first, Type::StructuredBuffer { .. });
                let made = c.body.values[i.results.at(0)];
                let raw = if is_raw { of_raw(made)? } else { &[] };
                // Nothing is ever missing from memory, which is what the status says.
                let status = i.results.iter().nth(1);
                let status = status.map(|v| self.value_slot(c, v));
                let align = if is_raw { alignment(raw) } else { 1 };
                each!(self, t, {
                    let (h, at) = (self.get(a, t), self.get(b, t));
                    if !at.is_multiple_of(align) {
                        w.event(Event::Undefined, i.loc);
                    }
                    let (p, leaves) = match is_raw {
                        true => (into(h & u32::MAX as u64, at), raw),
                        false => {
                            let p = into(h, at.saturating_mul(elements(h).1));
                            (p, of_elements(p, made)?)
                        }
                    };
                    self.load_into(w, p, leaves, t, i.loc, out);
                    if let Some(status) = status {
                        self.set(status, t, 1);
                    }
                });
            }
            Op::ByteStore => {
                let number;
                let leaves = match (
                    c.program.type_id_of(c.body, args[2]),
                    c.program.type_of(c.body, args[2]),
                ) {
                    (Some(t), _) => of_raw(t)?,
                    (None, Type::Scalar(s)) => {
                        number = [memory.raw_number(s)];
                        &number[..]
                    }
                    _ => return Err(unsupported(i, "a store of this type")),
                };
                let align = alignment(leaves);
                each!(self, t, {
                    let at = self.get(b, t);
                    if !at.is_multiple_of(align) {
                        w.event(Event::Undefined, i.loc);
                    }
                    let p = into(self.get(a, t) & u32::MAX as u64, at);
                    self.store(w, p, leaves, t, i.loc, |s, k| Some(s.get(d + k, t)));
                });
            }
            Op::Atomic => {
                let what = Atomic::from_bits(i.data);
                let Some(&Leaf {
                    kind: Kind::Scalar(s),
                    ..
                }) = leaves.first()
                else {
                    return Err(unsupported(i, "an atomic operation on this type"));
                };
                let writes = what != Atomic::Load;
                if writes && s.is_float() && matches!(what, Atomic::And | Atomic::Or | Atomic::Xor)
                {
                    return Err(unsupported(i, "a bitwise atomic operation on floats"));
                }
                each!(self, t, {
                    let p = self.pointer(a, t);
                    let mut old = 0;
                    // What a store replaces does not matter, even though the instruction gives it back.
                    let ignored = (what == Atomic::Store).then_some(Event::Undefined);
                    let problem = self.load(w, p, leaves, t, |_, v| old = v);
                    if let Some(e) = problem.filter(|_| problem != ignored) {
                        w.event(e, i.loc);
                    }
                    let (value, compare) = (self.get(b, t), self.get(d, t));
                    if let Some(new) =
                        memory::atomic(what, s, old, value, compare).filter(|_| writes)
                    {
                        self.store(w, p, leaves, t, i.loc, |_, _| Some(new));
                    }
                    if !i.results.is_empty() {
                        self.set(out, t, old);
                    }
                });
            }
            _ => return Err(unsupported(i, "this instruction")),
        }
        Ok(())
    }

    /// Gives an array with a length a place in memory, because the value of one without a length is an address.
    fn keep_elements<P: Expanded>(
        &mut self,
        w: &mut World<P>,
        c: Code<P>,
        id: InstId,
    ) -> Result<(), Fault> {
        let i = &c.body.insts[id];
        let from = c.body.args(id)[0];
        let a = self.slot(c, from);
        let out = self.value_slot(c, i.results.at(0));
        let to = c.program.module.types.get(c.body.values[i.results.at(0)]);
        let Type::RuntimeArray { elem, .. } = to else {
            return Err(unsupported(i, "this conversion"));
        };
        let leaves = c.program.leaves(elem);
        let memory = &*c.program.memory;
        let shape = memory.of_own(c.body.values[i.results.at(0)]);
        let all = c.program.slots_of(c.body, from);
        let size = memory.elements(shape).map_or(0, |e| e.bytes);
        let len = all / leaves.len().max(1);
        // Threads usually have the same resources, and need only one copy together.
        let mut last: Option<(usize, Pointer)> = None;
        each!(self, t, {
            let same = |s: &Self, l: usize| (0..all).all(|k| s.get(a + k, t) == s.get(a + k, l));
            let array = match last {
                Some((l, array)) if same(self, l) => array,
                _ => {
                    let p = w.allocate(size.saturating_mul(len as u64), i.loc)?;
                    let p = p.shaped(shape);
                    for n in 0..len {
                        let at = c.program.part(p, Behind::default(), to, n as u64);
                        let here = c.program.leaves_at(at, Behind::default(), leaves)?;
                        self.store(w, at, here, t, i.loc, |s, k| {
                            Some(s.get(a + n * leaves.len() + k, t))
                        });
                    }
                    last = Some((t, p));
                    p
                }
            };
            self.set_pointer(out, t, array);
        });
        Ok(())
    }

    pub fn load_into<P: Expanded>(
        &mut self,
        w: &mut World<P>,
        p: Pointer,
        leaves: &[Leaf],
        t: usize,
        loc: Loc,
        out: usize,
    ) {
        if let Some(e) = self.read_into(w, p, leaves, t, out) {
            w.event(e, loc);
        }
    }

    /// The same, but it only says what is wrong.
    fn read_into<P: Expanded>(
        &mut self,
        w: &World<P>,
        p: Pointer,
        leaves: &[Leaf],
        t: usize,
        out: usize,
    ) -> Option<Event> {
        // The list keeps its memory between loads, because this is the most frequent instruction of all.
        let mut held = core::mem::take(&mut self.held);
        held.clear();
        let problem = self.load(w, p, leaves, t, |_, v| held.push(v));
        for (k, &v) in held.iter().enumerate() {
            self.set(out + k, t, v);
        }
        self.held = held;
        problem
    }

    /// Adds to the hidden counter of a buffer and gives the values before and after.
    fn move_counter<P: Expanded>(
        &self,
        w: &mut World<P>,
        h: u64,
        by: u32,
        t: usize,
        loc: Loc,
    ) -> (u32, u32) {
        let helper = self.helper[t];
        match w.host.buffer_mut(Handle(h)) {
            None => {
                w.event(Event::MissingResource, loc);
                (0, 0)
            }
            Some(b) => {
                let (old, new) = (b.counter, b.counter.wrapping_add(by));
                if !helper {
                    b.counter = new;
                }
                (old, new)
            }
        }
    }
}
