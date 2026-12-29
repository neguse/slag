//! `bit_cast` between types that are not just numbers or vectors of the same size.
//!
//! Both sides are laid out by [`Rules::Scalar`], like upstream does it for this function.

use crate::Expansion;
use crate::func::{Copying, Replace};
use slag_base::{Diag, List, Map, Span, text};
use slag_ir::*;
use slag_sema::World;

/// How many numbers a type may have that is taken apart here. The largest value that an interface can ask for has this many.
pub(crate) const MAX_LEAVES: usize = 1 << 13;

/// A use of `bit_cast` between types of different sizes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Uneven {
    from: u64,
    to: u64,
    at: Span,
}

/// A number inside of a value, and where it stands in memory.
#[derive(Clone, Copy, Debug)]
struct Leaf {
    at: u64,
    scalar: Scalar,
    value: Val,
}

/// What is inside of a value.
#[derive(Default)]
struct Leaves {
    numbers: List<Leaf>,
    /// Resources, which have no bits and stay what they are. The values that they become are matched by type and order.
    handles: List<(TypeId, Val)>,
    /// The types of the resources that have a new place.
    placed: List<TypeId>,
    /// How many numbers and resources the new value has so far.
    made: usize,
    sizes: Sizes,
}

/// The size and the alignment of structs that have been measured, because a value asks for them at each level.
type Sizes = Map<StructId, (u64, u64)>;

impl Leaves {
    /// Counts one more number or resource of the new value. `None` when these are too many.
    fn count(&mut self) -> Option<()> {
        self.made += 1;
        (self.made <= MAX_LEAVES).then_some(())
    }
}

/// How the numbers of a matrix follow each other, and what happens to resources.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Order {
    /// By rows, whatever the type says. This is what `bit_cast` does, which takes only numbers of the same size.
    Rows,
    /// The way in which memory has the matrix, because a host writes the bits.
    Memory,
    /// Like [`Order::Memory`], for values inside of a box, which has places of their own for resources.
    Box,
}

fn size_of(s: Scalar) -> u64 {
    match s {
        Scalar::Bool => 4,
        s => s.bits() as u64 / 8,
    }
}

/// The unsigned integer with the size of a number.
fn bits_type(s: Scalar) -> Scalar {
    match size_of(s) {
        1 => Scalar::U8,
        2 => Scalar::U16,
        4 => Scalar::U32,
        _ => Scalar::U64,
    }
}

/// Whether a value of this type names something that a program cannot look into.
pub(crate) fn is_handle(t: Type) -> bool {
    matches!(
        t,
        Type::Texture(_)
            | Type::Sampler { .. }
            | Type::ByteBuffer { .. }
            | Type::StructuredBuffer { .. }
            | Type::ConstantBuffer { .. }
            | Type::ParameterBlock { .. }
            | Type::AccelerationStructure
            | Type::Untyped { .. }
            | Type::String
    )
}

impl Replace<'_> {
    pub(crate) fn bit_cast(
        &mut self,
        c: &mut Copying<'_>,
        v: Val,
        to: TypeId,
        order: Order,
    ) -> Val {
        let from = self.val_type(c, v);
        if from == to {
            return v;
        }
        if order == Order::Box && self.x.dynamic.is_lost {
            // Nothing will come of this program, and the reason can be that a value is too large to be copied.
            return Val::constant(self.x.module.consts.add(Const::Undef(to)));
        }
        let is_pointer =
            |t| matches!(self.x.module.types.get(t), Type::Ptr { space, .. } if space.is_device());
        if is_pointer(from) && is_pointer(to) {
            return c.out.val(Op::PtrCast, 0, &[v], to);
        }
        if self.x.stored_whole(to) == Some(from) {
            return c.out.val(Op::Make, 0, &[v], to);
        }
        if self.x.stored_whole(from) == Some(to) {
            return c.out.val(Op::Field, 0, &[v], to);
        }
        let plain = |t: Type| match t {
            Type::Scalar(s) | Type::Vector(s, _) if s != Scalar::Bool => {
                Some(s.bits() * t.width().unwrap_or(1))
            }
            _ => None,
        };
        let (a, b) = (
            plain(self.x.module.types.get(from)),
            plain(self.x.module.types.get(to)),
        );
        if a.is_some() && a == b {
            return c.out.val(Op::BitCast, 0, &[v], to);
        }
        if order == Order::Rows
            && let (Some((a, _)), Some((b, _))) = (self.extent(from), self.extent(to))
        {
            // The size of a box can still grow, so this is only a mistake when it is still so in the end.
            let at = self.x.at;
            self.x.uneven.insert(
                (from, to),
                (a != b).then_some(Uneven { from: a, to: b, at }),
            );
        }
        let mut leaves = Leaves::default();
        let made = self
            .spread(c, v, from, 0, order, &mut leaves)
            .and_then(|_| {
                leaves.numbers.sort_by_key(|l| l.at);
                self.gather(c, to, 0, order, &mut leaves)
            });
        match made {
            Some(v) => v,
            None => {
                let is_opaque = self.x.holds_handle(from) || self.x.holds_handle(to);
                if self.x.dynamic.is_lost {
                    // The reason has been reported.
                } else if is_opaque && order != Order::Box {
                    let what = "a resource, a sampler or a text has no bits that could be read as another type";
                    let d = Diag::error(41014, self.x.at, what);
                    self.w
                        .diags
                        .push(d.help("convert only the numbers, each on its own"));
                } else {
                    self.x.unsupported(
                        self.w,
                        text!("'bit_cast' between types like these"),
                        "convert the parts of the value one by one",
                    );
                }
                Val::constant(self.x.module.consts.add(Const::Undef(to)))
            }
        }
    }
    /// Converts every element of an array.
    pub(crate) fn cast_array(&mut self, c: &mut Copying<'_>, v: Val, to: TypeId) -> Val {
        let from = self.val_type(c, v);
        let types = &self.x.module.types;
        let (
            Type::Array { elem, len, .. },
            Type::Array {
                elem: old,
                len: had,
                ..
            },
        ) = (types.get(to), types.get(from))
        else {
            if matches!(types.get(to), Type::LateArray { .. }) {
                let what = "the conversion of an array whose length the host decides";
                self.x
                    .unsupported(self.w, what, "copy the elements in a loop");
                return Val::constant(self.x.module.consts.add(Const::Undef(to)));
            }
            return c.out.val(Op::Cast, 0, &[v], to);
        };
        if len != had {
            let what = text!("an array of {had} elements in the place of one of {len}");
            self.x
                .unsupported(self.w, what, "give both arrays the same length");
            return Val::constant(self.x.module.consts.add(Const::Undef(to)));
        }
        if len as usize > MAX_LEAVES {
            self.x.unsupported(
                self.w,
                text!("the conversion of an array of {len} elements"),
                "copy the elements in a loop",
            );
            return Val::constant(self.x.module.consts.add(Const::Undef(to)));
        }
        let mut parts = List::new();
        for i in 0..len {
            let k = Const::Scalar(Scalar::U32, i as u64);
            let k = Val::constant(self.x.module.consts.add(k));
            let one = c.out.val(Op::Elem, 0, &[v, k], old);
            parts.push(self.cast_array(c, one, elem));
        }
        c.out.val(Op::Make, 0, &parts, to)
    }
    /// Converts a number or vector to one with another number of components, which only the library asks for.
    pub(crate) fn resize(
        &mut self,
        c: &mut Copying<'_>,
        v: Val,
        from: TypeId,
        to: TypeId,
    ) -> Option<Val> {
        let types = &mut self.x.module.types;
        let (have, want) = (types.get(from).width()?, types.get(to).width()?);
        let (old, new) = (types.get(from).scalar()?, types.get(to).scalar()?);
        if have == want {
            return None;
        }
        let kept = have.min(want);
        let cut = types.vector(old, kept);
        let part = types.vector(new, kept);
        let zero = types.scalar(new);
        let mut v = v;
        if kept < have {
            let first = Swizzle::new(&[0, 1, 2, 3][..kept as usize]);
            v = c.out.val(Op::Swizzle, first.0, &[v], cut);
        }
        if old != new {
            v = c.out.val(Op::Cast, 0, &[v], part);
        }
        if kept < want {
            let zero = Val::constant(self.x.zero(zero));
            let mut parts = List::from([v]);
            parts.extend((kept..want).map(|_| zero));
            v = c.out.val(Op::Make, 0, &parts, to);
        }
        Some(v)
    }
    /// Whether there is nothing in a value that has to be copied. Structs can contain empty ones very often.
    fn is_hollow(&mut self, t: TypeId, order: Order, known: &mut Sizes) -> bool {
        let extent = self.extent_for(t, order, known);
        extent.is_some_and(|(size, _)| size == 0) && !self.x.holds_handle(t)
    }
    pub(crate) fn extent(&mut self, t: TypeId) -> Option<(u64, u64)> {
        self.extent_for(t, Order::Memory, &mut Sizes::new())
    }
    fn extent_for(&mut self, t: TypeId, order: Order, known: &mut Sizes) -> Option<(u64, u64)> {
        let r = self.x.finish_structs(self.w);
        self.caught(r)?;
        match order {
            Order::Box => self.x.extent_with(t, &|t| self.x.inside(t), known),
            _ => self.x.extent_with(t, &|_| None, known),
        }
    }
    fn fields(&mut self, s: StructId) -> Option<List<TypeId>> {
        let r = self.x.finish_structs(self.w);
        self.caught(r)?;
        Some(
            self.x.module.structs[s]
                .fields
                .iter()
                .map(|f| f.ty)
                .collect(),
        )
    }
    /// The parts of a composite type, each with its place. `None` for anything else.
    fn parts(&mut self, t: TypeId, order: Order, known: &mut Sizes) -> Option<List<(TypeId, u64)>> {
        let (elem, n) = match self.x.module.types.get(t) {
            Type::Vector(s, n) => (self.x.module.types.scalar(s), n as u64),
            Type::CoopVec { scalar, len } => (self.x.module.types.scalar(scalar), len as u64),
            Type::Array { elem, len, .. } => (elem, len as u64),
            Type::Struct(s) => {
                let mut at = 0u64;
                let mut out = List::new();
                for f in self.fields(s)? {
                    let (n, a) = self.extent_for(f, order, known)?;
                    at = at.checked_next_multiple_of(a)?;
                    out.push((f, at));
                    at = at.checked_add(n)?;
                }
                return Some(out);
            }
            _ => return None,
        };
        let (size, align) = self.extent_for(elem, order, known)?;
        let stride = size.checked_next_multiple_of(align)?;
        if n > MAX_LEAVES as u64 {
            return None;
        }
        Some((0..n).map(|i| (elem, i * stride)).collect())
    }
    /// The places of the numbers of a matrix, row by row.
    fn matrix_places(t: Type, order: Order) -> Option<(Scalar, List<List<u64>>)> {
        let Type::Matrix {
            scalar,
            rows,
            cols,
            major,
        } = t
        else {
            return None;
        };
        let by_rows = order == Order::Rows || major == Major::Row;
        let place = |r: u64, c: u64| match by_rows {
            true => (r * cols as u64 + c) * size_of(scalar),
            false => (c * rows as u64 + r) * size_of(scalar),
        };
        let row = |r| (0..cols as u64).map(|c| place(r, c)).collect();
        Some((scalar, (0..rows as u64).map(row).collect()))
    }
    fn element(&mut self, c: &mut Copying<'_>, v: Val, i: usize, ty: TypeId) -> Val {
        let i = Const::Scalar(Scalar::U32, i as u64);
        let i = Val::constant(self.x.module.consts.add(i));
        c.out.val(Op::Elem, 0, &[v, i], ty)
    }
    /// Takes a value apart into its numbers.
    fn spread(
        &mut self,
        c: &mut Copying<'_>,
        v: Val,
        t: TypeId,
        at: u64,
        order: Order,
        out: &mut Leaves,
    ) -> Option<()> {
        if order == Order::Box && self.x.is_opaque(self.x.module.types.get(t)) {
            out.handles.push((t, v));
            return (out.handles.len() <= MAX_LEAVES).then_some(());
        }
        if self.x.is_address(self.x.module.types.get(t)) {
            let number = self.x.module.types.scalar(Scalar::U64);
            let v = c.out.val(Op::PtrToInt, 0, &[v], number);
            return self.spread(c, v, number, at, order, out);
        }
        if let Some((s, places)) = Self::matrix_places(self.x.module.types.get(t), order) {
            let elem = self.x.module.types.scalar(s);
            let line = self.x.module.types.vector(s, places[0].len() as u32);
            for (i, row) in places.iter().enumerate() {
                let v = self.element(c, v, i, line);
                for (k, offset) in row.iter().enumerate() {
                    // A row with a single number is this number.
                    let v = match line == elem {
                        true => v,
                        false => self.element(c, v, k, elem),
                    };
                    self.spread(c, v, elem, at + offset, order, out)?;
                }
            }
            return Some(());
        }
        if let Type::Scalar(scalar) = self.x.module.types.get(t) {
            out.numbers.push(Leaf {
                at,
                scalar,
                value: v,
            });
            return (out.numbers.len() <= MAX_LEAVES).then_some(());
        }
        let is_struct = matches!(self.x.module.types.get(t), Type::Struct(_));
        for (i, (part, offset)) in self
            .parts(t, order, &mut out.sizes)?
            .into_iter()
            .enumerate()
        {
            if self.is_hollow(part, order, &mut out.sizes) {
                continue;
            }
            let v = if is_struct {
                c.out.val(Op::Field, i as u32, &[v], part)
            } else {
                self.element(c, v, i, part)
            };
            self.spread(c, v, part, at + offset, order, out)?;
        }
        Some(())
    }
    /// Puts a value together from the numbers of another one.
    fn gather(
        &mut self,
        c: &mut Copying<'_>,
        t: TypeId,
        at: u64,
        order: Order,
        leaves: &mut Leaves,
    ) -> Option<Val> {
        if order == Order::Box && self.x.is_opaque(self.x.module.types.get(t)) {
            leaves.count()?;
            let before = leaves.placed.iter().filter(|p| **p == t).count();
            leaves.placed.push(t);
            let mut same = leaves.handles.iter().filter(|(ty, _)| *ty == t);
            // The value in the box has another type, which has no resource like this one.
            let none = || Val::constant(self.x.module.consts.add(Const::Undef(t)));
            return Some(same.nth(before).map_or_else(none, |(_, v)| *v));
        }
        if self.x.is_address(self.x.module.types.get(t)) {
            leaves.count()?;
            let v = self.gather_number(c, Scalar::U64, at, &leaves.numbers);
            return Some(c.out.val(Op::IntToPtr, 0, &[v], t));
        }
        if let Some((s, places)) = Self::matrix_places(self.x.module.types.get(t), order) {
            let line = self.x.module.types.vector(s, places[0].len() as u32);
            let mut rows = List::new();
            for row in places {
                leaves.count()?;
                let number = |offset| self.gather_number(c, s, at + offset, &leaves.numbers);
                let numbers: List<Val> = row.into_iter().map(number).collect();
                rows.push(match &numbers[..] {
                    &[one] => one,
                    all => c.out.val(Op::Make, 0, all, line),
                });
            }
            return Some(c.out.val(Op::Make, 0, &rows, t));
        }
        if let Type::Scalar(s) = self.x.module.types.get(t) {
            leaves.count()?;
            return Some(self.gather_number(c, s, at, &leaves.numbers));
        }
        if self.is_hollow(t, order, &mut leaves.sizes) {
            return Some(Val::constant(self.x.zero(t)));
        }
        let mut parts = List::new();
        for (part, offset) in self.parts(t, order, &mut leaves.sizes)? {
            parts.push(self.gather(c, part, at + offset, order, leaves)?);
        }
        Some(c.out.val(Op::Make, 0, &parts, t))
    }
    /// `leaves` stand in the order of their places.
    fn gather_number(&mut self, c: &mut Copying<'_>, s: Scalar, at: u64, leaves: &[Leaf]) -> Val {
        let size = size_of(s);
        let ty = self.x.module.types.scalar(s);
        // A value can have thousands of numbers, and this happens for each of them.
        let first = leaves.partition_point(|l| l.at + size_of(l.scalar) <= at);
        let last = first + leaves[first..].partition_point(|l| l.at < at + size);
        let leaves = &leaves[first..last];
        let same = |l: &&Leaf| l.at == at && l.scalar == s;
        if let Some(l) = leaves.iter().find(same) {
            return l.value;
        }
        let bits = bits_type(s);
        let word = self.x.module.types.scalar(bits);
        let mut all: Option<Val> = None;
        for l in leaves {
            // The bits of the other number, moved to where this one has them.
            let own = bits_type(l.scalar);
            let own_type = self.x.module.types.scalar(own);
            let mut v = match l.scalar {
                Scalar::Bool => c.out.val(Op::Cast, 0, &[l.value], own_type),
                x if x == own => l.value,
                _ => c.out.val(Op::BitCast, 0, &[l.value], own_type),
            };
            if l.at < at {
                v = self.shift(c, Op::Shr, v, own, (at - l.at) * 8);
            }
            if own != bits {
                v = c.out.val(Op::Cast, 0, &[v], word);
            }
            if l.at > at {
                v = self.shift(c, Op::Shl, v, bits, (l.at - at) * 8);
            }
            all = Some(match all {
                Some(a) => c.out.val(Op::BitOr, 0, &[a, v], word),
                None => v,
            });
        }
        let Some(v) = all else {
            return Val::constant(self.x.zero(ty));
        };
        match s {
            Scalar::Bool => c.out.val(Op::Cast, 0, &[v], ty),
            s if s == bits => v,
            _ => c.out.val(Op::BitCast, 0, &[v], ty),
        }
    }
    fn shift(&mut self, c: &mut Copying<'_>, op: Op, v: Val, s: Scalar, by: u64) -> Val {
        let ty = self.x.module.types.scalar(s);
        let by = self.x.module.consts.add(Const::Scalar(s, by));
        c.out.val(op, 0, &[v, Val::constant(by)], ty)
    }
}

impl Expansion {
    /// Reports uses of `bit_cast` between types of different sizes.
    pub(crate) fn report_uneven(&mut self, w: &mut World) {
        if self.dynamic.is_lost {
            self.uneven.clear();
        }
        for &Uneven { from, to, at } in self.uneven.values().flatten() {
            let d = Diag::error(
                41202,
                at,
                text!("'bit_cast' cannot make a value of {to} bytes from one of {from} bytes"),
            );
            w.diags
                .push(d.help("convert the value to a type of the right size first"));
        }
        self.uneven.clear();
    }
    /// The size and the alignment of a type whose structs all have their fields. `None` for one whose bits are not known.
    pub(crate) fn extent(&self, t: TypeId) -> Option<(u64, u64)> {
        self.extent_with(t, &|_| None, &mut Sizes::new())
    }
    /// The same for a value inside of a box, where resources take up no bits.
    pub(crate) fn extent_inside(&self, t: TypeId) -> Option<(u64, u64)> {
        self.extent_with(t, &|t| self.inside(t), &mut Sizes::new())
    }
    /// The size of what has no bits, inside of a box.
    fn inside(&self, t: Type) -> Option<(u64, u64)> {
        self.is_opaque(t).then_some((0, 1))
    }
    fn is_opaque(&self, t: Type) -> bool {
        is_handle(t) && !self.is_address(t)
    }
    /// Whether the bits of a value are an address.
    fn is_address(&self, t: Type) -> bool {
        matches!(t, Type::Ptr { .. }) || t == Type::String && self.has_text_addresses
    }
    pub(crate) fn holds_handle(&self, t: TypeId) -> bool {
        contains(&self.module.types, &self.module.structs, t, |t| {
            self.is_opaque(t)
        })
    }
    /// The types of the resources inside of a value, in their order. Stops after [`MAX_LEAVES`].
    pub(crate) fn handles_in(&self, t: TypeId, out: &mut List<TypeId>) {
        if out.len() > MAX_LEAVES || !self.holds_handle(t) {
            return;
        }
        match self.module.types.get(t) {
            Type::Array { elem, len, .. } => {
                for _ in 0..len {
                    self.handles_in(elem, out);
                    if out.len() > MAX_LEAVES {
                        break;
                    }
                }
            }
            // Nobody knows how many there are, which is as bad as too many.
            Type::LateArray { .. } => out.resize(MAX_LEAVES + 1, t),
            Type::Struct(s) => {
                for f in &self.module.structs[s].fields {
                    self.handles_in(f.ty, out);
                }
            }
            _ => out.push(t),
        }
    }
    /// `known` has the structs that have been measured, because others can contain them very often.
    fn extent_with(
        &self,
        t: TypeId,
        other: &dyn Fn(Type) -> Option<(u64, u64)>,
        known: &mut Sizes,
    ) -> Option<(u64, u64)> {
        // What follows may use the gap behind the last element or field.
        let repeated = |(size, align): (u64, u64), n: u64| {
            let stride = size.checked_next_multiple_of(align)?;
            let last = n.checked_sub(1).map_or(0, |_| size);
            Some((
                stride.checked_mul(n.saturating_sub(1))?.checked_add(last)?,
                align,
            ))
        };
        match self.module.types.get(t) {
            Type::Scalar(s) => Some((size_of(s), size_of(s))),
            Type::Vector(s, n) => repeated((size_of(s), size_of(s)), n as u64),
            Type::CoopVec { scalar, len } => {
                repeated((size_of(scalar), size_of(scalar)), len as u64)
            }
            Type::Matrix {
                scalar, rows, cols, ..
            } => repeated(
                (size_of(scalar), size_of(scalar)),
                rows as u64 * cols as u64,
            ),
            t if self.is_address(t) => Some((8, 8)),
            Type::Array { elem, len, .. } => {
                let e = self.extent_with(elem, other, known)?;
                repeated(e, len as u64)
            }
            Type::Struct(s) => {
                if let Some(&extent) = known.get(&s) {
                    return Some(extent);
                }
                let (mut size, mut align) = (0u64, 1);
                for f in &self.module.structs[s].fields {
                    let (n, a) = self.extent_with(f.ty, other, known)?;
                    size = size.checked_next_multiple_of(a)?.checked_add(n)?;
                    align = align.max(a);
                }
                known.insert(s, (size, align));
                Some((size, align))
            }
            t => other(t),
        }
    }
}
