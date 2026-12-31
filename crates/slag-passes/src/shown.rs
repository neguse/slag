//! Settles which variables of the source a debugger will show.
//!
//! Lowering marks every variable of the source with [`flags::SHOWN`] when some output of the request describes variables.
//! Here the marks go away for all other outputs, and from variables whose type no output describes.
//! What a function gets by its address is a variable of the source as well. Its memory belongs to a caller, so it is told here what it is called.
//! The same holds for what an entry point gets in the place of a variable outside of functions.

use crate::facts::{Tables, split};
use slag_base::{List, Loc, Name, Range, Table};
use slag_ir::*;

/// Whether the output can say how a debugger has to read a value of this type. Without a platform it describes no variables.
///
/// A pointer that does not lead to the memory of the device is no number.
/// A type that the target lacks may be gone at the end, and must not come back only to be shown.
/// Resources have no bits, but the data beside them can be shown.
fn can_be_shown(t: &Tables<'_>, platform: Option<&Platform>, ty: TypeId) -> bool {
    let Some(platform) = platform else {
        return false;
    };
    let has = |wanted: &dyn Fn(Type) -> bool| contains(t.types, t.structs, ty, wanted);
    let is_data = |t| {
        let is_whole = matches!(
            t,
            Type::Struct(_)
                | Type::Array { .. }
                | Type::LateArray { .. }
                | Type::RuntimeArray { .. }
        );
        !is_whole && !t.is_resource()
    };
    let is_hidden = |t| match t {
        Type::Ptr { space, .. } => !space.is_device() || platform.lang.is_d3d(),
        Type::CoopMat { .. } => !platform.has_coop_mat(),
        Type::Outlet { .. }
        | Type::Node { .. }
        | Type::RayQuery { .. }
        | Type::HitObject
        | Type::String
        | Type::Void => true,
        t if t.is_coop_matrix_or_tensor() => !platform.has_tensors(),
        t => t.scalar().is_some_and(|s| !platform.has_scalar(s)),
    };
    !has(&is_hidden) && (has(&is_data) || !has(&Type::is_resource))
}

/// Leaves the marks that hold for the output, whose platform is given if it describes variables.
pub fn settle(m: &mut Module<Mono>, platform: Option<&Platform>) {
    let (t, funcs) = split(m);
    for (_, f) in funcs.iter_mut() {
        let Body { insts, values, .. } = &mut f.body;
        for (_, i) in insts.iter_mut() {
            let Some(v) = i.results.first().filter(|_| i.op == Op::Var) else {
                continue;
            };
            let ok = matches!(t.types.get(values[v]), Type::Ptr { to, .. } if can_be_shown(&t, platform, to));
            if !ok {
                i.flags &= !flags::SHOWN;
            }
        }
        // The names in a function of the library say nothing to somebody who reads the user's code.
        if platform.is_none() || f.span.is_unknown() {
            continue;
        }
        let given = f.params.iter().zip(f.body.params().iter());
        let given: List<Given> = given
            .filter(|(p, _)| p.name != Name::NONE)
            .filter_map(|(p, v)| {
                let ty = match t.types.get(f.body.values[v]) {
                    Type::Ptr {
                        to,
                        space: Space::Local,
                    } => to,
                    // Any other value is shown by the variable that lowering has made for it.
                    _ if p.variable.is_some() => f.body.values[v],
                    _ => return None,
                };
                can_be_shown(&t, platform, ty).then_some(Given {
                    value: v,
                    name: p.name,
                    loc: p.loc,
                    ty,
                })
            })
            .collect();
        if !given.is_empty() {
            f.body = Copier::run(&f.body, &mut Introduce(given));
        }
    }
}

/// The values that something other than [`Op::Tell`] needs.
///
/// What a debugger shows is no reason to refuse a program, so a pass that follows values to where they come from gives up the others.
pub(crate) fn needed(b: &Body<Mono>) -> Table<ValueId, bool> {
    let mut needed = Table::new();
    needed.resize(b.values.len(), false);
    // What gives each value, and what each parameter or result of a construct gets from the jumps.
    let defs = b.definitions();
    let mut given: Table<ValueId, List<Val>> = Table::new();
    given.resize(b.values.len(), List::new());
    let mut open: List<Val> = List::new();
    for i in b.walk() {
        let inst = &b.insts[i];
        let args = b.args(i);
        let param = |of: InstId, k: usize| b.regions[b.insts[of].regions.at(k)].params;
        let to = match inst.op {
            Op::Tell => continue,
            Op::Break => b.insts[InstId(inst.data)].results,
            Op::Continue => param(InstId(inst.data), 1),
            Op::Next => param(InstId(inst.data), 0),
            Op::Loop => param(i, 0),
            op => {
                if !op.is_removable() {
                    open.extend_from_slice(args);
                }
                continue;
            }
        };
        for (v, a) in to.iter().zip(args) {
            given[v].push(*a);
        }
    }
    while let Some(v) = open.pop() {
        let Some(v) = v.as_value().filter(|v| !needed[*v]) else {
            continue;
        };
        needed[v] = true;
        open.extend_from_slice(&given[v]);
        if let Some(i) = defs[v].filter(|i| !b.insts[*i].op.has_regions()) {
            open.extend_from_slice(b.args(i));
        }
    }
    needed
}

/// Makes a variable of a function that takes the place of one outside of functions. Its address has the type `ptr`.
pub(crate) fn variable(
    c: &mut Copier<'_, Mono, Mono>,
    t: &Tables<'_>,
    g: GlobalId,
    ptr: TypeId,
    platform: Option<&Platform>,
) -> Val {
    let own = &t.globals[g];
    let is_shown = can_be_shown(t, platform, own.ty);
    let around = c.out.loc;
    if is_shown {
        c.out.loc = own.span.start;
    }
    let var = c.out.emit(Op::Var, own.name.0, &[], &[ptr]);
    if is_shown {
        c.out.set_flags(var, flags::SHOWN);
    }
    c.out.loc = around;
    c.out.result(var, 0)
}

/// A parameter that is the address of a variable or its value.
struct Given {
    value: ValueId,
    name: Name,
    loc: Loc,
    ty: TypeId,
}

/// Tells at the start of a function what its parameters are called.
struct Introduce(List<Given>);

impl Edit<Mono, Mono> for Introduce {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, _: &mut Copier<'_, Mono, Mono>, _: InstId) -> bool {
        false
    }
    /// The first call is for the parameters of the function, so this is its start.
    fn made(&mut self, c: &mut Copier<'_, Mono, Mono>, _: Range<ValueId>) {
        for g in core::mem::take(&mut self.0) {
            c.out.loc = g.loc;
            let shown = c.out.val(Op::Shown, g.name.0, &[], g.ty);
            let v = c.val(Val::value(g.value), self);
            c.out.loc = Loc::NONE;
            c.out.emit(Op::Tell, 0, &[shown, v], &[]);
        }
    }
}
