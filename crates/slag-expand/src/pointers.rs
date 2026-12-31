//! Pointers to memory that is not reached through another pointer.
//!
//! On a CPU everything has an address of the same kind.
//! On a GPU each kind of memory has its own, and most have none that a program could keep.

use crate::Expansion;
use crate::bits::is_handle;
use crate::func::{Copying, Replace};
use slag_base::{Diag, List, Name, Span, text};
use slag_ir::*;
use slag_lower::{BORROWED, STRICT};
use slag_sema::World;

/// Whether an address leads to memory that others can read and write at the same time.
pub(crate) fn is_seen_by_others(address: Type) -> bool {
    matches!(
        address,
        Type::Ptr { space, .. } if space.is_device() || matches!(space, Space::Shared | Space::Storage)
    )
}

/// Whether a function has to work on the place itself that an address leads to, not on a copy.
///
/// A copy is a local variable, and the body of a function that got a `static` variable has the addresses of that other memory.
pub(crate) fn has_to_stay(address: Type) -> bool {
    let space = match address {
        Type::Ptr { space, .. } => space,
        _ => return false,
    };
    space == Space::Private || is_seen_by_others(address)
}

impl Expansion {
    /// Whether the program runs on a CPU, where the memory of a function has an address like any other.
    pub(crate) fn is_for_cpu(&mut self) -> bool {
        self.uses_target = true;
        self.program.target.has.only_target() == Cap::find("cpu_kernel_cpp")
    }
}

impl Expansion {
    /// The memory that a pointer with this layout points to.
    pub(crate) fn device_memory(&mut self, w: &mut World, layout: TermId) -> Space {
        let rules = self.rules(w, layout);
        self.named_memory(w, rules)
    }
    pub(crate) fn named_memory(&mut self, w: &mut World, rules: Rules) -> Space {
        Space::device(rules).unwrap_or_else(|| {
            let what = text!("a pointer to data with the layout '{}'", rules.name());
            self.unsupported(w, what, "use another layout, such as 'ScalarDataLayout'");
            Space::Device
        })
    }
    /// Reports a class on a target that has no memory for objects.
    pub(crate) fn check_objects(&mut self, w: &mut World, class: Sym) {
        // Nobody can change a class that comes with slag, so its place is that of the struct that has one.
        let is_ours = w.comes_with_compiler(class);
        let place = if is_ours { self.holder } else { Some(class) };
        if self.is_for_cpu() || !self.refused.insert(place.unwrap_or(class)) {
            return;
        }
        let name = text!("{}", w.sym_name(class));
        let (code, what, used) = match self.is_for_host {
            true => (
                39031,
                text!("the host cannot give a shader objects of the class '{name}'"),
                "it is part of a parameter here",
            ),
            false => (
                55219,
                text!("only a CPU has memory for the objects of the class '{name}'"),
                "it is used here",
            ),
        };
        let d = match place {
            Some(s) => Diag::error(code, w.syms[s].span, what).note(self.at, used),
            None => Diag::error(code, self.at, what),
        };
        w.diags.push(d.help(match is_ours {
            true => "an array with a fixed length needs no such memory",
            false => "use a struct in the code for this target",
        }));
    }
}

impl Replace<'_> {
    /// Makes the address of a place, or a pointer to another type, into a pointer of the source language.
    pub(crate) fn point(&mut self, c: &mut Copying<'_>, id: InstId) {
        let i = c.src.insts[id];
        let args = c.vals(c.src.args(id), self);
        if i.data == BORROWED {
            self.borrow(c, id, args[0]);
            return;
        }
        let to = self.result_type(c, id);
        let from = self.val_type(c, args[0]);
        let space_of = |t: Type| match t {
            Type::Ptr { space, .. } => Some(space),
            _ => None,
        };
        let types = &self.x.module.types;
        let (Some(old), Some(new)) = (space_of(types.get(from)), space_of(types.get(to))) else {
            self.give_nothing(c, id);
            return;
        };
        if from == to && old.is_device() {
            self.instead(c, id, args[0]);
            return;
        }
        if old.is_device() && new.is_device() || self.x.is_for_cpu() {
            self.emit(c, id, &args, to);
            return;
        }
        if from == to {
            self.instead(c, id, args[0]);
            return;
        }
        // A variable with a resource stands for the resource, and its memory plays no part.
        let types = &self.x.module.types;
        let is_resource =
            matches!(types.get(from), Type::Ptr { to, .. } if is_handle(types.get(to)));
        if old == Space::Local && i.data == STRICT && !is_resource {
            let word = Span::at(self.x.at.start, "__getAddress".len());
            let at = match self.w.sources.text(word) == "__getAddress" {
                true => word,
                false => self.x.at,
            };
            let d = Diag::error(
                31160,
                at,
                "a variable of a function has no address on this target",
            )
            .token(at);
            self.w.diags.push(d.help(
                "pass the variable as 'inout' instead, or keep the value in a buffer or in 'groupshared' memory",
            ));
            self.give_nothing(c, id);
            return;
        }
        // A pass finds out later what is done with the address.
        self.emit(c, id, &args, to);
    }

    /// A step from a pointer to something without a size. All others stay as they are.
    ///
    /// Over an array without a length it goes to the next element.
    /// From a pointer to `void` only SPIR-V has one, because its pointers always have the distance of two elements.
    pub(crate) fn step(&mut self, c: &mut Copying<'_>, id: InstId) -> bool {
        let ty = self.result_type(c, id);
        let Type::Ptr { to, space } = self.x.module.types.get(ty) else {
            return false;
        };
        match self.x.module.types.get(to) {
            Type::RuntimeArray { elem, .. } => {
                let args = c.vals(c.src.args(id), self);
                let one = self.x.module.types.ptr(elem, space);
                let first = c.out.val(Op::PtrCast, 0, &[args[0]], one);
                let next = c.out.val(Op::PtrOffset, 0, &[first, args[1]], one);
                let whole = c.out.val(Op::PtrCast, 0, &[next], ty);
                self.instead(c, id, whole);
                true
            }
            Type::Void => {
                self.x.uses_target = true;
                if self.x.program.target.has.only_target() != Cap::find("spirv") {
                    let what = text!("a step from a pointer to 'void', which has no size");
                    self.x.unsupported(
                        self.w,
                        what,
                        "convert it to a pointer to a type with a size first, such as 'uint8_t*'",
                    );
                }
                false
            }
            _ => false,
        }
    }
    pub(crate) fn wrong_alignment(&mut self) {
        let what = "the alignment of a load or store has to be a power of two";
        let d = Diag::error(41301, self.x.at, what);
        self.w
            .diags
            .push(d.help("write 1, 2, 4, 8 or another power of two"));
    }
    /// A load or store about which the program says more. Behind its own arguments are the alignment and maybe the scope.
    pub(crate) fn access(&mut self, c: &mut Copying<'_>, id: InstId) {
        let i = c.src.insts[id];
        let args = c.vals(c.src.args(id), self);
        let own = match i.op {
            Op::Load => 1,
            Op::CoopStore => 3,
            Op::CoopMatLoad => 4,
            Op::CoopMatStore => 5,
            _ => 2,
        };
        let number = |k: usize| match self.x.module.consts.get(args.get(own + k)?.as_const()?) {
            Const::Scalar(_, n) => Some(*n as u32),
            _ => None,
        };
        let (align, scope) = (number(0), number(1));
        let align = align.filter(|a| a.is_power_of_two());
        if align.is_none() {
            self.wrong_alignment();
        }
        if args.len() > own + 1 && scope.is_none() {
            let d = Diag::error(
                39999,
                self.x.at,
                "the scope of a load or store has to be known while compiling",
            );
            self.w
                .diags
                .push(d.help("write a value of 'MemoryScope', such as 'MemoryScope.Device'"));
        }
        // The library numbers the scopes like SPIR-V does.
        let scope = scope.and_then(|s| match s {
            1 => Some(Scope::Device),
            2 => Some(Scope::Workgroup),
            3 => Some(Scope::Subgroup),
            4 => Some(Scope::Invocation),
            5 => Some(Scope::QueueFamily),
            _ => {
                let what = text!("this scope of a load or store");
                self.x.unsupported(
                    self.w,
                    what,
                    "write a value of 'MemoryScope', such as 'MemoryScope.Workgroup'",
                );
                None
            }
        });
        let results: List<TypeId> = i.results.iter().map(|_| self.result_type(c, id)).collect();
        let told = MemoryUse { align, scope };
        let new = c.out.emit(i.op, told.to_bits(), &args[..own], &results);
        if let Some(r) = i.results.first() {
            c.map(r, c.out.result(new, 0));
        }
    }

    /// Checks that nothing has to happen when the new object goes away. The instruction itself stays as it is.
    pub(crate) fn make_object(&mut self, c: &mut Copying<'_>, id: InstId) -> bool {
        let made = c.src.insts[id].results.first();
        let class = made.map(|v| self.w.terms.get(c.src.values[v]));
        if let Some(Term::Ref { sym, .. }) = class
            && self.w.ends_with_code(sym)
        {
            let name = text!("{}", self.w.sym_name(sym));
            let what = text!("an object of the class '{name}', which has a '__deinit'");
            self.x.unsupported(
                self.w,
                what,
                "do what '__deinit' does in a method, and call that",
            );
        }
        false
    }

    fn borrow(&mut self, c: &mut Copying<'_>, id: InstId, place: Val) {
        let from = self.val_type(c, place);
        let is_lent = is_seen_by_others(self.x.module.types.get(from))
            || self.w.takes_addresses() && self.x.is_for_cpu();
        self.lent.insert(c.src.insts[id].results.at(0), is_lent);
        if is_lent {
            self.instead(c, id, place);
            return;
        }
        let borrowed = c.src.insts[id].results.at(0);
        let to = self.pointee(c.src.values[borrowed]);
        let types = &mut self.x.module.types;
        if let Type::Ptr { space, .. } = types.get(from)
            && matches!(space, Space::Local | Space::Private)
        {
            self.borrowed.insert(borrowed, place);
        }
        let ty = types.ptr(to, Space::Local);
        let v = c.out.val(Op::Var, Name::NONE.0, &[], ty);
        self.instead(c, id, v);
    }

    /// Passes what a call borrows itself and not a copy, if the function takes or returns a pointer.
    ///
    /// It can give the address of what it borrowed away in one, and the copy would hide what the program writes there after the call.
    pub(crate) fn lend(&mut self, c: &Copying<'_>, id: InstId, args: &mut [Val]) {
        if self.borrowed.is_empty() || !self.w.takes_addresses() {
            return;
        }
        let results = c.src.insts[id].results.iter();
        let given = results.map(|r| Edit::<Generic, Mono>::ty(self, c.src.values[r]));
        let mut types: List<TypeId> = given.collect();
        types.extend(args.iter().map(|&a| self.val_type(c, a)));
        // A struct may still wait for its fields, among which the pointer is.
        let r = self.x.finish_structs(self.w);
        self.caught(r);
        let m = &self.x.module;
        if !types
            .iter()
            .any(|&t| holds_pointers(&m.types, &m.structs, t))
        {
            return;
        }
        for (old, new) in c.src.args(id).iter().zip(args) {
            if let Some(v) = old.as_value()
                && let Some(&place) = self.borrowed.get(&v)
            {
                self.lent.insert(v, true);
                *new = place;
            }
        }
    }

    /// Whether a load or store only copies a place that is passed itself to or from a variable that does not exist.
    pub(crate) fn copies_lent_place(&mut self, c: &mut Copying<'_>, id: InstId) -> bool {
        let mut args = c.src.args(id).iter().filter_map(|a| a.as_value());
        if !args.any(|v| self.lent.get(&v) == Some(&true)) {
            return false;
        }
        if let Some(v) = c.src.insts[id].results.first() {
            self.lent.insert(v, true);
        }
        true
    }

    /// Whether an optional has a value. `None` when it is not one of a pointer.
    pub(crate) fn has_pointer(&mut self, c: &mut Copying<'_>, v: Val) -> Option<Val> {
        if !self.is_pointer(c, v) {
            return None;
        }
        let types = &mut self.x.module.types;
        let (word, flag) = (types.scalar(Scalar::U64), types.scalar(Scalar::Bool));
        let zero = Val::constant(self.x.module.consts.add(Const::Scalar(Scalar::U64, 0)));
        let address = c.out.val(Op::PtrToInt, 0, &[v], word);
        Some(c.out.val(Op::Ne, 0, &[address, zero], flag))
    }
    pub(crate) fn is_pointer(&mut self, c: &Copying<'_>, v: Val) -> bool {
        matches!(self.type_at(c, v), Type::Ptr { .. })
    }
    /// An optional of the pointer type `ty`. It is null when it has no value.
    pub(crate) fn pointer_if(&mut self, c: &mut Copying<'_>, v: Val, has: Val, ty: TypeId) -> Val {
        let known = has.as_const().map(|k| self.x.module.consts.get(k).clone());
        if let Some(Const::Scalar(_, 1)) = known {
            return v;
        }
        let null = Val::constant(self.x.zero(ty));
        c.out.val(Op::Select, 0, &[has, v, null], ty)
    }
}
