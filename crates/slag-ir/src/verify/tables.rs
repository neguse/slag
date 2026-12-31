//! The rules for what the tables of a module hold: types, constants, structs and what stages exchange.

use super::Verifier;
use crate::module::*;
use crate::types::*;
use slag_base::{List, Set, text};

/// More numbers than any target passes between stages. The passes report a value with so many.
const MOST_NUMBERS: u32 = 1 << 16;

/// Whether a place where a stage exchanges something can have factors of tessellation.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Factors {
    None,
    /// What the function for a patch gives. The front half refuses every type but numbers and arrays of them.
    Given,
    /// What a domain shader takes. The front half refuses the same, but does not look into an array of structs.
    Taken,
    /// The front half does not look at the type, so a source can have a matrix here, of which some targets take the rows.
    Unseen,
}

impl<P: Expanded> Verifier<'_, P> {
    /// Whether the parts of a constant are those that its type has.
    ///
    /// Folding takes a part out of a constant without looking at the type again, so a wrong one would become an operand of any instruction.
    pub(super) fn composite(&mut self, ty: TypeId, parts: &[ConstId]) -> bool {
        let types: List<TypeId> = parts.iter().map(|&c| self.m.const_type(c)).collect();
        let len = match self.m.ty(ty) {
            Type::Struct(s) => {
                let fields = self.m.structs[s].fields.iter().map(|f| f.ty);
                return fields.eq(types.iter().copied());
            }
            Type::Vector(_, n) => n as u32,
            Type::Matrix { rows, .. } => rows as u32,
            Type::Array { len, .. } | Type::CoopVec { len, .. } => len,
            _ => return false,
        };
        let elem = self.m.elem_type(ty);
        types.len() == len as usize && types.iter().all(|&t| Some(t) == elem)
    }
    /// Whether a type is made of what such a type can hold.
    pub(super) fn type_parts(&mut self, t: Type) {
        let is_void = |v: &Self, t: TypeId| v.m.ty(t) == Type::Void;
        let what = match t {
            Type::Texture(t) if self.m.ty(t.elem).width().is_none() => {
                "the elements of a texture are neither numbers nor vectors"
            }
            // Only the size of what is there is unknown behind an address that the program keeps.
            Type::Ptr { to, space } if is_void(self, to) && !space.is_device() => {
                "a variable has no type"
            }
            Type::Array { elem, .. }
            | Type::LateArray { elem, .. }
            | Type::RuntimeArray { elem, .. }
            | Type::StructuredBuffer { elem, .. }
            | Type::ConstantBuffer { elem, .. }
            | Type::ParameterBlock { elem, .. }
                if is_void(self, elem) || !self.is_value(elem) =>
            {
                "the elements are no values"
            }
            Type::Ptr { to, .. } if !self.is_value(to) => {
                "a variable holds the address of another one"
            }
            _ => return,
        };
        self.check(false, || what.into());
    }
    /// Checks the fields of a struct.
    pub(super) fn struct_def(&mut self, d: &StructDef) {
        for f in d.fields.iter() {
            let is_value = self.m.ty(f.ty) != Type::Void && self.is_value(f.ty);
            self.check(is_value, || text!("a field is no value"));
        }
    }
    /// Checks what an entry point exchanges with the stages around it or with the hardware.
    ///
    /// The source can give any semantic to a value that stays inside of the program, so this must not look at those.
    /// This is not for globals, where the first array can be one of vertices, whose numbers are all the same.
    pub(super) fn exchanged(&mut self, e: &EntryPoint) {
        let funcs = self.funcs;
        for (id, is_patch) in [(Some(e.func), false), (e.setup.patch, true)] {
            let Some(f) = id.and_then(|f| funcs.get(f)) else {
                continue;
            };
            let place = text!("function {}", self.names.get(f.name));
            for (p, v) in f.params.iter().zip(f.body.params().iter()) {
                let ty = f.body.values[v];
                let ty = match self.m.ty(ty) {
                    Type::Ptr { to, .. } if p.mode != Mode::In => to,
                    Type::Outlet { of, .. } => of,
                    _ => ty,
                };
                // Everywhere else the passes report that the stage has no factors there.
                let factors = match p.mode {
                    Mode::In if !is_patch && e.stage == Stage::Domain && p.patch.is_none() => {
                        Factors::Taken
                    }
                    Mode::Out if is_patch => Factors::Unseen,
                    _ => Factors::None,
                };
                (self.place, self.span) = (place.clone(), f.span);
                self.reached(ty, p.io, factors);
            }
            let factors = match is_patch {
                true => Factors::Given,
                false => Factors::None,
            };
            (self.place, self.span) = (place, f.span);
            self.reached(f.result, f.result_io, factors);
        }
    }
    /// Checks a value that is exchanged, and all fields that it has inside.
    fn reached(&mut self, ty: TypeId, io: Option<Io>, factors: Factors) {
        // A struct can be in more places than there is time for, so this looks at each only once for all that can count for its fields.
        let mut seen = Set::new();
        let mut open = List::new();
        open.extend(self.one_exchanged(ty, io, None, factors));
        while let Some(inner) = open.pop() {
            if !seen.insert(inner) {
                continue;
            }
            let (id, outer, factors) = inner;
            let d = &self.m.structs[id];
            let fields = d.fields.clone();
            (self.place, self.span) = (text!("struct {}", self.names.get(d.name)), d.span);
            for f in fields.iter() {
                open.extend(self.one_exchanged(f.ty, f.io, outer, factors));
            }
        }
    }
    /// Checks one value, and gives the struct that it is or has in an array, with what counts for its fields.
    ///
    /// `outer` is what the semantic around it says, if there is one: whether everything inside is a factor.
    fn one_exchanged(
        &mut self,
        ty: TypeId,
        io: Option<Io>,
        outer: Option<bool>,
        factors: Factors,
    ) -> Option<(StructId, Option<bool>, Factors)> {
        // Each location of the value counts on from the first one, and at the end of the numbers two of them would be the same.
        // The source can do that with the number of a semantic, so the passes report it there.
        let ends = io.and_then(|io| io.location).is_none_or(|n| {
            let left = u32::MAX - n;
            left >= MOST_NUMBERS || self.numbers_in(ty, &mut MOST_NUMBERS.clone()) <= left + 1
        });
        self.check(ends, || {
            text!("the locations of a value that stages exchange do not end")
        });
        let is_named = |io: &Io| {
            let is_silent = self.names.get(io.semantic).is_empty();
            io.system.is_some() || io.location.is_some() || !is_silent
        };
        let is_factor = |io: Io| {
            matches!(
                io.system,
                Some(System::TessFactor | System::InsideTessFactor)
            )
        };
        let outer = outer.or(io.filter(is_named).map(is_factor));
        let mut inner = self.m.ty(ty);
        let is_array = matches!(inner, Type::Array { .. });
        while let Type::Array { elem, .. } = inner {
            inner = self.m.ty(elem);
        }
        // A target has factors as one list of numbers, so the passes take the numbers out of the array.
        // They take a struct apart before, but only when it is in no array.
        // Distances need no such rule, because they are taken out of matrices and structs as well.
        let is_list = match inner {
            Type::Scalar(_) | Type::Vector(..) => true,
            Type::Matrix { .. } => !is_array && factors == Factors::Unseen,
            _ => !is_array,
        };
        let is_wrong = factors != Factors::None && outer == Some(true) && !is_list;
        self.check(!is_wrong, || {
            text!("factors are something else than numbers or an array of them")
        });
        let Type::Struct(id) = inner else {
            return None;
        };
        let factors = match factors {
            Factors::Taken if is_array => Factors::Unseen,
            _ => factors,
        };
        Some((id, outer, factors))
    }
    /// How many locations a value takes, and [`MOST_NUMBERS`] for more than that.
    ///
    /// `left` is how many types this may still look at, because a struct can have more parts than there is time for.
    fn numbers_in(&self, ty: TypeId, left: &mut u32) -> u32 {
        if *left == 0 {
            return MOST_NUMBERS;
        }
        *left -= 1;
        let n = match self.m.ty(ty) {
            Type::Struct(s) => {
                let fields = self.m.structs[s].fields.iter();
                fields.fold(0, |n: u32, f| n.saturating_add(self.numbers_in(f.ty, left)))
            }
            Type::Array { elem, len, .. } => len.saturating_mul(self.numbers_in(elem, left)),
            _ => self.m.types.locations(ty),
        };
        n.min(MOST_NUMBERS)
    }
}
