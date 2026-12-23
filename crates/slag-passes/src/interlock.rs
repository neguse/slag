//! Resources whose accesses follow the order in which the primitives were drawn.
//!
//! HLSL and Metal keep that order themselves. The others keep it only between two instructions,
//! which this pass puts around everything that an entry point does, unless the program says where they go.

use crate::facts::split;
use slag_base::{List, Table};
use slag_ir::*;

const BEGIN: u32 = 0;
const END: u32 = 1;

/// The functions that contain one of the instructions, themselves or through what they call. `order` has callees first.
///
/// GLSL allows them only in `main`, so these functions have to be put in the place of their calls.
pub fn users(m: &Module<Mono>, order: &[FuncId]) -> Table<FuncId, bool> {
    let mut users: Table<FuncId, bool> = m.funcs.iter().map(|_| false).collect();
    for &f in order {
        let b = &m.funcs[f].body;
        users[f] = b.order.as_slice().iter().any(|&i| match b.insts[i].op {
            Op::Interlock => true,
            Op::Call => users[FuncId(b.insts[i].data)],
            _ => false,
        });
    }
    users
}

fn is_ordered(t: Type) -> bool {
    let access = match t {
        Type::Texture(t) => t.access,
        Type::StructuredBuffer { access, .. } | Type::ByteBuffer { access } => access,
        _ => return false,
    };
    access == Access::Ordered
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
                if b.insts[i].op == Op::Call {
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
