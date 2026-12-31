//! Resources that nothing has ever set, and elements of arrays that have none.
//!
//! There is no declaration that such a resource could name.
//! What it would do is undefined, so an instruction that uses it is left out, and its results can be any values.
//! That works only where the use is one instruction. Where the resource would have to be handed on, the program is refused.

use super::*;

/// The number of the warnings about variables that nothing has set before something reads them.
pub const NEVER_SET: u32 = 41016;

/// Reports calls that get a struct with resources of which nothing has been set.
///
/// This has to run before calls are replaced by the bodies of their functions, because afterwards nobody can tell which programs had such a call.
pub fn check_calls(m: &Module<Mono>, order: &[FuncId], diags: &mut Diags) {
    // A struct that the program does not declare stands for a texture with its own sampler, which is one resource like any other.
    let is_struct = |ty: TypeId| matches!(m.types.get(ty), Type::Struct(s) if m.structs[s].declared.is_some() && holds_in(m, ty));
    let is_unset = |v: &Val| {
        let c = v.as_const().map(|c| m.consts.get(c));
        matches!(c, Some(Const::Undef(ty)) if is_struct(*ty))
    };
    let mut once = OncePerPlace::new();
    for &f in order {
        let b = &m.funcs[f].body;
        for &i in b.order.as_slice() {
            let is_call = b.insts[i].op == Op::Call;
            if is_call && b.args(i).iter().any(is_unset) && once.is_first(b.insts[i].loc, ()) {
                diags.push(never_set(b.insts[i].loc, 1));
            }
        }
    }
}

fn never_set(loc: Loc, width: usize) -> Diag {
    let what = "a resource is used here that has never been set";
    Diag::error(56003, Span::at(loc, width), what)
        .help("give the variable a value on every way that leads here")
}

impl Rewrite<'_, '_, '_> {
    pub(super) fn report_unset(&mut self, loc: Loc, width: usize) {
        if !self.failed {
            self.failed = true;
            self.s.diags.push(never_set(loc, width));
        }
    }
    /// Whether the target refuses what is done with a resource that is not there.
    ///
    /// Elsewhere upstream declares a variable without a value for it. A program that only comes there with other arguments compiles, so it has to compile here, too.
    pub(super) fn needs_all(&self) -> bool {
        let lang = self.s.platform.lang;
        !lang.is_d3d() && lang != Lang::Metal
    }
    /// Reports the use of a resource from an `Optional` that is always `none`, or from a list that does not give it.
    ///
    /// Such a value is all zeros and not undefined, so the program has said that there is nothing.
    /// Gives whether that is so, because then nothing else has to be said about the use.
    pub(super) fn report_none(&mut self, loc: Loc, v: Val) -> bool {
        if self.failed || !v.is_const() || Facts::<Mono>::is_undef(self.t, v) {
            return false;
        }
        let ty = Facts::<Mono>::const_ty(self.t, v);
        if !self.t.types.get(ty).is_resource() {
            return false;
        }
        let at = Span::at(loc, 1);
        let d = match self.needs_all() {
            true => Diag::error(56004, at, "a resource is used here, but there is none"),
            // The instruction goes away, and one message about that is enough.
            false if !self.s.warned.is_first(loc, NEVER_SET) => return true,
            false => Diag::warning(56004, at, "there is no resource here, so this does nothing"),
        };
        self.failed |= self.needs_all();
        self.s.diags.push(
            d.here("it comes from an 'Optional' that is always 'none', or from a list like '{}' that leaves it out")
                .help("give a resource there, or ask 'hasValue' before one from an 'Optional' is used"),
        );
        true
    }
    /// Whether an operand is a buffer with a counter where the target has only separate buffers for the two.
    ///
    /// Upstream makes a struct of them there, and refuses such structs when nothing of them is set.
    pub(super) fn has_counter_beside(&mut self, b: &Body<Mono>, v: Val) -> bool {
        let ty = whole_type(self.t, b, v);
        let is_counted = matches!(
            self.t.types.get(ty),
            Type::StructuredBuffer {
                access: Access::Append | Access::Consume,
                ..
            }
        );
        is_counted && !self.s.platform.lang.is_d3d()
    }
    /// Whether a type is that of an address in a buffer or variable. Those in the memory of the device are numbers.
    pub(super) fn is_place(&self, ty: TypeId) -> bool {
        matches!(self.t.types.get(ty), Type::Ptr { space, .. } if !space.is_device())
    }
    /// Whether an operand of an instruction is an element of an array that has none, also when a call or a struct has passed it.
    pub(super) fn uses_empty_array(&mut self, b: &Body<Mono>, id: InstId) -> bool {
        let defs = self.defs.get_or_insert_with(|| b.definitions());
        let mut open = List::from(b.args(id));
        let mut seen = Set::new();
        while let Some(at) = open.pop() {
            let Some(v) = at.as_value().filter(|v| seen.insert(*v)) else {
                continue;
            };
            let Some(i) = defs[v] else {
                if b.params().contains(v) && self.s.hollow.contains(&self.copy) {
                    return true;
                }
                continue;
            };
            let args = b.args(i);
            match b.insts[i].op {
                Op::Elem | Op::ElemPtr | Op::Cast if is_empty_array(self.t, b, args[0]) => {
                    return true;
                }
                Op::Elem | Op::ElemPtr | Op::BufPtr | Op::ConstPtr | Op::TexPart => {
                    open.push(args[0]);
                }
                Op::Load | Op::Cast | Op::Field | Op::FieldPtr => open.push(args[0]),
                Op::Make => open.extend_from_slice(args),
                _ => {}
            }
        }
        false
    }
    /// Warns about an instruction that goes away because it uses a resource which has never been set.
    pub(super) fn warn_unset(&mut self, b: &Body<Mono>, id: InstId) {
        let loc = b.insts[id].loc;
        // Often there has been a warning about the variable, and then nobody shows this one.
        if !self.failed && self.s.warned.is_first(loc, NEVER_SET) {
            let (what, help) = match self.uses_empty_array(b, id) {
                true => (
                    "the resource that is used here comes from an array without elements, so this does nothing",
                    "give the array at least one element, or leave this out",
                ),
                false => (
                    "nothing has set the resource that is used here, so this does nothing",
                    "give the variable, or the field that holds the resource, a value first",
                ),
            };
            let d = Diag::warning(NEVER_SET, Span::at(loc, 1), what);
            self.s.diags.push(d.help(help));
        }
    }
    /// Leaves out an instruction that uses a resource which is not there.
    /// Somebody has said so before.
    pub(super) fn leave_out(&mut self, c: C, id: InstId) {
        for v in c.src.insts[id].results.iter() {
            let ty = self.ty(c.src.values[v]);
            // What uses an address would still be there, and no target can write through one that is undefined.
            if self.is_place(ty) {
                self.report_unset(c.src.insts[id].loc, 1);
            }
            let any = Facts::<Mono>::undef(self.t, ty);
            self.set(c, v, Part::Data(any));
        }
    }
}
