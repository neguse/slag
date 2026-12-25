//! Variables that a debugger shows although they hold resources.
//!
//! A resource has no bits that a debugger could read, so such a variable is described by the data that is left of its type.
//! No value is the variable as a whole any more, so each part of the data is told by itself.

use super::*;

/// The most parts that a variable is told in. One with more is not shown, because each change of it would write all of them.
const PARTS: usize = 256;

impl Splitter<'_> {
    /// Makes the types that describe the variables of a function, before its new body is written.
    pub(super) fn describe(&mut self, m: &mut Module<Mono>, b: &Body<Mono>) {
        for (_, i) in b.insts.iter().filter(|(_, i)| i.op == Op::Shown) {
            self.without_resources(m, b.values[i.results.at(0)]);
        }
    }
}

impl Rewrite<'_, '_, '_> {
    /// Describes a variable that holds resources by its data.
    pub(super) fn show_data(&mut self, c: C, id: InstId) {
        let i = c.src.insts[id];
        let v = i.results.at(0);
        let ty = c.src.values[v];
        let left = self.s.types.get(&ty).copied().flatten();
        let part = match left.filter(|_| data_beside(self.t, ty) <= PARTS) {
            Some(left) => Part::Data(c.out.val(Op::Shown, i.data, &[], left)),
            None => Part::Nothing,
        };
        self.set(c, v, part);
    }
    /// Tells a variable what it is from now on, as far as that is data.
    pub(super) fn tell_data(&mut self, c: C, id: InstId) {
        let src = c.src;
        let [variable, value, steps @ ..] = src.args(id) else {
            unreachable!("a variable is told a value");
        };
        let Part::Data(shown) = self.part(c, *variable) else {
            return;
        };
        let mut ty = whole_type(self.t, src, *variable);
        let mut told = List::from([shown, shown]);
        for &step in steps {
            let k = Facts::<Mono>::number(self.t, step).unwrap_or(0) as u32;
            let Some(left) = self.number_left(ty, k) else {
                return;
            };
            told.push(self.uint(left));
            ty = match Facts::<Mono>::shape(self.t, ty) {
                Shape::Struct(fields) => fields[k as usize],
                Shape::Array(e, _) | Shape::Open(e) => e,
                Shape::Matrix(e, _) | Shape::Vector(e, _) => e,
                _ => ty,
            };
        }
        let part = self.part(c, *value);
        self.tell_part(c, &part, ty, &mut told);
    }
    /// The number of a member after the resources are gone. `None` when the member is one of them.
    fn number_left(&mut self, ty: TypeId, k: u32) -> Option<u32> {
        if !holds(self.t, ty) {
            return Some(k);
        }
        let left = self.s.types.get(&ty).copied().flatten()?;
        let Type::Struct(s) = self.t.types.get(left) else {
            // An array keeps all of its elements.
            return Some(k);
        };
        let (_, kept) = &self.s.shrunk.structs[&s];
        kept.iter().position(|old| *old == k).map(|k| k as u32)
    }
    /// `told` has the operands of the instruction. Its second one is the value, which is known only here.
    fn tell_part(&mut self, c: C, part: &Part, whole: TypeId, told: &mut List<Val>) {
        if *part == Part::Nothing {
            return;
        }
        if !holds(self.t, whole) {
            told[1] = self.data(c, part.clone(), whole);
            if !Facts::<Mono>::is_undef(self.t, told[1]) {
                c.out.emit(Op::Tell, 0, told, &[]);
            }
            return;
        }
        let Part::Parts(parts) = self.spread(c, part, whole) else {
            return;
        };
        let tys = parts_of(self.t, whole);
        for (k, (part, ty)) in parts.iter().zip(tys).enumerate() {
            if let Some(k) = self.number_left(whole, k as u32) {
                told.push(self.uint(k));
                self.tell_part(c, part, ty, told);
                told.pop();
            }
        }
    }
}
