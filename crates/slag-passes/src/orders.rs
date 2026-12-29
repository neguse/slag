//! Atomic operations that order the loads and stores around them.
//!
//! SPIR-V says the order in the instruction. The others have only weak atomic operations, and barriers around them do the same.

use crate::atomics::space_of;
use crate::literals::{literal_operands, place_operands};
use slag_base::{Code, Diag, Diags, List, Map, Range, Severity, Span, text};
use slag_ir::*;

/// The target cannot keep an order, so other threads may see the loads and stores in another one.
const LOST: Code = Code::own(510);

/// How a target can keep an order.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Instruction,
    Barriers,
    /// Every barrier there waits for all threads of the group, and one thread alone would wait forever.
    None,
    /// Only later versions have barriers with an order.
    TooOld((u8, u8)),
    /// Nothing there is as strong.
    TooWeak,
}

fn way(platform: &Platform, op: Atomic, order: Order) -> Way {
    if order == Order::Relaxed {
        return Way::Instruction;
    }
    match platform.lang {
        Lang::Interp => Way::Instruction,
        Lang::Wgsl => Way::None,
        Lang::Metal if platform.allows((3, 2)) => Way::Barriers,
        Lang::Metal => Way::TooOld((3, 2)),
        _ if order == Order::Sequential => Way::TooWeak,
        // Vulkan refuses the half of an order that means nothing for a load or a store.
        Lang::Spirv => match op {
            Atomic::Load if order.releases() => Way::Barriers,
            Atomic::Store if order.acquires() => Way::Barriers,
            _ => Way::Instruction,
        },
        _ => Way::Barriers,
    }
}

/// The name in the core library.
fn written(order: Order) -> &'static str {
    match order {
        Order::Relaxed => "Relaxed",
        Order::Acquire => "Acquire",
        Order::Release => "Release",
        Order::AcquireRelease => "AcquireRelease",
        Order::Sequential => "SeqCst",
    }
}

/// Moves the orders of atomic instructions from the operands to `data`, where emitters look for them,
/// and puts barriers around the instructions whose order the target does not have.
///
/// Gives `None` when an order is not known or cannot be kept. An instruction with a weaker order would be wrong.
pub fn settle(
    m: &mut Module<Mono>,
    used: &[FuncId],
    platform: &Platform,
    diags: &mut Diags,
) -> Option<()> {
    let before = diags.errors();
    let lang = platform.lang.title();
    for &f in used {
        let mut around: Map<InstId, Around> = Map::new();
        for k in 0..m.funcs[f].body.order.len() {
            let id = m.funcs[f].body.order.as_slice()[k];
            let i = m.funcs[f].body.insts[id];
            if !matches!(i.op, Op::Atomic | Op::TexAtomic) {
                continue;
            }
            let place = Span::at(i.loc, 1);
            let Some((order, failed)) = take_orders(m, f, id) else {
                diags.push(
                    Diag::error(40012, place, "expected a compile-time constant")
                        .help("name the memory order here, like 'MemoryOrder.Acquire'"),
                );
                continue;
            };
            let way = way(platform, Atomic::from_bits(i.data), order);
            let (kept, kept_failed) = match way {
                Way::Instruction => (order, failed),
                _ => (Order::Relaxed, Order::Relaxed),
            };
            m.funcs[f].body.insts[id].data =
                Atomic::with_order(Atomic::with_order(i.data, 0, kept), 1, kept_failed);
            let name = written(order);
            match way {
                Way::Instruction => {}
                Way::Barriers => {
                    around.insert(id, Around::of(m, &m.funcs[f].body, id, order));
                }
                Way::None => {
                    let what = text!(
                        "{lang} has no atomic operations with the memory order '{name}', so other threads may see the accesses around it in another order"
                    );
                    diags.push(Diag::new(Severity::Warning, LOST, place, what).help(
                        "use a function like 'DeviceMemoryBarrierWithGroupSync', where all threads of the group wait",
                    ));
                }
                Way::TooOld(since) => {
                    let what = text!("the memory order '{name}'");
                    diags.push(platform.too_old(since, &what, place));
                }
                Way::TooWeak => {
                    let what =
                        text!("{lang} has no atomic operations with the memory order '{name}'");
                    diags.push(Diag::error(55204, place, what).help(
                        "use 'MemoryOrder.AcquireRelease', which is the strongest order there",
                    ));
                }
            }
        }
        if !around.is_empty() {
            let new = Copier::run(&m.funcs[f].body, &mut Split { around });
            m.funcs[f].body = new;
        }
    }
    (diags.errors() == before).then_some(())
}

/// Takes the orders away from the operands of an instruction: that of the whole and that of a comparison that fails.
fn take_orders(m: &mut Module<Mono>, f: FuncId, id: InstId) -> Option<(Order, Order)> {
    let b = &mut m.funcs[f].body;
    let at = literal_operands(&b.insts[id], b.args(id), place_operands(&m.types, b, id));
    let mut orders = List::new();
    for v in &b.args(id)[at] {
        match m.consts.get(v.as_const()?) {
            Const::Scalar(_, n) => orders.push(Order::from_bits(*n as u32)),
            _ => return None,
        }
    }
    let args = &mut b.insts[id].args;
    *args = Range::new(args.start, args.end - orders.len() as u32);
    // A comparison that fails stores nothing, so there is nothing to release. It may not order more than one that succeeds.
    let failed = match orders.get(1) {
        Some(Order::Sequential) => Order::Sequential,
        Some(o) => Order::of(o.acquires(), false),
        None => Order::Relaxed,
    };
    let whole = orders.first().copied().unwrap_or(Order::Relaxed);
    Some((whole.with(failed), failed))
}

/// Where the barriers for an instruction stand, and which memory they order.
#[derive(Clone, Copy)]
struct Around {
    barrier: Barrier,
    order: Order,
}

impl Around {
    fn of(m: &Module<Mono>, b: &Body<Mono>, id: InstId, order: Order) -> Around {
        let i = b.insts[id];
        let mut barrier = Barrier::from_bits(0);
        if i.op == Op::TexAtomic {
            barrier.images = true;
        } else if let Some(Space::Shared | Space::Payload) = space_of(m, b, b.args(id)[0]) {
            barrier.shared = true;
        } else {
            barrier.buffers = true;
        }
        let scope = Scope::from_bits(i.data >> 8 & 0xff);
        barrier.wave = scope == Scope::Subgroup;
        // No thread of another group can reach shared memory.
        barrier.device = !barrier.shared && matches!(scope, Scope::Device | Scope::QueueFamily);
        Around { barrier, order }
    }
}

struct Split {
    around: Map<InstId, Around>,
}

impl Edit<Mono, Mono> for Split {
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
        let Some(&Around { barrier, order }) = self.around.get(&id) else {
            return false;
        };
        c.out.loc = c.src.insts[id].loc;
        if order.releases() {
            c.out.emit(Op::Barrier, barrier.to_bits(), &[], &[]);
        }
        c.copy(id, self);
        if order.acquires() {
            c.out.emit(Op::Barrier, barrier.to_bits(), &[], &[]);
        }
        true
    }
}
