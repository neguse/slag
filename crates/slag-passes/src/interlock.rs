//! Resources whose accesses follow the order in which the primitives were drawn.
//!
//! HLSL and Metal keep that order themselves. The others keep it only between two instructions,
//! which this pass puts around everything that an entry point does, unless the program says where they go.

use crate::calls;
use crate::facts::split;
use slag_base::{Code, Diag, Diags, List, Names, Severity, Table, text};
use slag_ir::*;

const LOST: Code = Code::own(514);

const BEGIN: u32 = 0;
const END: u32 = 1;

/// The functions that contain one of the instructions, themselves or through what they call. `order` has callees first.
///
/// GLSL allows them only in `main`, so these functions have to be put in the place of their calls.
pub fn users(m: &Module<Mono>, order: &[FuncId]) -> Table<FuncId, bool> {
    calls::reaching_ops(&m.funcs, order, &[Op::Interlock])
}

fn is_ordered(t: Type) -> bool {
    let access = match t {
        Type::Texture(t) => t.access,
        Type::StructuredBuffer { access, .. } | Type::ByteBuffer { access } => access,
        _ => return false,
    };
    access == Access::Ordered
}

/// Warns about exported functions that use such a resource where only a fragment shader can keep the order.
pub fn warn_exported(m: &Module<Mono>, platform: &Platform, names: &Names, diags: &mut Diags) {
    let is_metal = platform.lang == Lang::Metal;
    if !is_metal && !platform.lang.is_khronos() {
        return;
    }
    for (f, func) in m.funcs.iter().filter(|(_, f)| f.inline.is_exported()) {
        let used = m.reached([f]).1;
        let mut used: List<GlobalId> = used.iter().copied().collect();
        used.sort_unstable();
        let is_ordered =
            |g: &&GlobalId| contains(&m.types, &m.structs, m.globals[**g].ty, is_ordered);
        for g in used.iter().filter(is_ordered) {
            let (own, name) = (names.get(m.globals[*g].name), names.get(func.name));
            let what = text!(
                "in {}, the exported function '{name}' does not keep the accesses to '{own}' in the order of the primitives",
                platform.lang.title()
            );
            let help = match is_metal {
                true => text!("declare what is passed for '{own}' with '[[raster_order_group(0)]]' there"),
                false => "in its 'main', call 'beginInvocationInterlockARB()' before this function and 'endInvocationInterlockARB()' after it".into(),
            };
            diags.push(
                Diag::new(Severity::Warning, LOST, func.span, what)
                    .here("only the shader that calls it can do that")
                    .help(help),
            );
        }
    }
}

/// Puts the two instructions around the body of each fragment shader that uses such a resource.
pub fn keep_order(m: &mut Module<Mono>, platform: &Platform) {
    if !platform.lang.is_khronos() {
        return;
    }
    let mut entries: List<FuncId> = List::new();
    for (_, e) in m.entries.iter() {
        if e.stage == Stage::Fragment && !entries.contains(&e.func) {
            entries.push(e.func);
        }
    }
    for f in entries {
        let (mut ordered, mut said) = (false, false);
        let mut seen: Table<FuncId, bool> = m.funcs.iter().map(|_| false).collect();
        let mut open = List::from([f]);
        while let Some(f) = open.pop() {
            if core::mem::replace(&mut seen[f], true) {
                continue;
            }
            let b = &m.funcs[f].body;
            for &i in b.order.as_slice() {
                said |= b.insts[i].op == Op::Interlock;
                if b.insts[i].op.names_function() {
                    open.push(FuncId(b.insts[i].data));
                }
                ordered |= b.args(i).iter().any(|a| {
                    let g = a.as_const().map(|c| m.consts.get(c));
                    matches!(g, Some(Const::Global(g)) if contains(&m.types, &m.structs, m.globals[*g].ty, is_ordered))
                });
            }
        }
        if ordered && !said {
            let (_, funcs) = split(m);
            let mut edit = Around { begun: false };
            let new = Copier::run(&funcs[f].body, &mut edit);
            funcs[f].body = new;
        }
    }
}

struct Around {
    begun: bool,
}

impl Edit<Mono, Mono> for Around {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        if !core::mem::replace(&mut self.begun, true) {
            c.out.emit(Op::Interlock, BEGIN, &[], &[]);
        }
        if c.src.insts[id].op == Op::Return {
            c.out.emit(Op::Interlock, END, &[], &[]);
        }
        false
    }
}
