//! Operands that an instruction needs to know, because targets take them only as constants.

use slag_base::{Diag, Diags, List, Range, Span, Table, text};
use slag_ir::*;

/// The operands of an instruction that have to be constants.
///
/// `place` says how many operands name the place of an atomic instruction.
fn literal_operands(i: &Inst, args: &[Val], place: usize) -> core::ops::Range<usize> {
    let last = args.len().saturating_sub(1)..args.len();
    let none = 0..0;
    match i.op {
        Op::DescriptorHeap => last,
        Op::Atomic | Op::TexAtomic => place - 1 + Atomic::from_bits(i.data).operands()..args.len(),
        Op::TexSample => {
            let s = Sample::from_bits(i.data);
            let end = args.len() - (s.min_level && !args.is_empty()) as usize;
            if s.offset { end - 1..end } else { none }
        }
        Op::TexGather if Sample::from_bits(i.data).offsets => {
            args.len().saturating_sub(4)..args.len()
        }
        Op::Wave => match Wave::from_bits(i.data) {
            Wave::Rotate if args.len() > 2 => last,
            w if w.combination().is_some() && args.len() > 1 => last,
            _ => none,
        },
        _ => none,
    }
}

/// How many operands name the place of an atomic instruction. That is one address, or what leads to a texel.
fn place_operands(types: &Types, b: &Body<Mono>, i: InstId) -> usize {
    if b.insts[i].op != Op::TexAtomic {
        return 1;
    }
    let texture = b.args(i)[0].as_value().map(|v| types.get(b.values[v]));
    match texture {
        Some(Type::Texture(t)) => t.place_operands(),
        _ => 2,
    }
}

/// Finds the functions that hand a parameter on to such an operand, or whose result is one.
/// Only in the place of their calls can the value be known.
pub fn users(m: &Module<Mono>, order: &[FuncId]) -> Table<FuncId, bool> {
    users_of(m, order, |b, i| {
        literal_operands(&b.insts[i], b.args(i), place_operands(&m.types, b, i))
    })
}

/// The same for other operands, which `literal` names for each instruction except calls.
pub fn users_of(
    m: &Module<Mono>,
    order: &[FuncId],
    literal: impl Fn(&Body<Mono>, InstId) -> core::ops::Range<usize>,
) -> Table<FuncId, bool> {
    let mut wanted: Table<FuncId, List<bool>> = m
        .funcs
        .iter()
        .map(|(_, f)| f.body.params().iter().map(|_| false).collect())
        .collect();
    let mut gives: Table<FuncId, bool> = m.funcs.iter().map(|_| false).collect();
    for &f in order {
        let b = &m.funcs[f].body;
        let mut waiting: List<ValueId> = List::new();
        for &i in b.order.as_slice() {
            let (inst, args) = (&b.insts[i], b.args(i));
            if inst.op == Op::Call {
                let of = &wanted[FuncId(inst.data)];
                let known = args.iter().zip(of.iter()).filter(|(_, w)| **w);
                waiting.extend(known.filter_map(|(a, _)| a.as_value()));
            } else {
                let known = args[literal(b, i)].iter();
                waiting.extend(known.filter_map(|a| a.as_value()));
            }
        }
        if waiting.is_empty() {
            continue;
        }
        let defs = b.definitions();
        let mut seen: Table<ValueId, bool> = Table::new();
        seen.resize(b.values.len(), false);
        while let Some(v) = waiting.pop() {
            if core::mem::replace(&mut seen[v], true) {
                continue;
            }
            match defs[v] {
                Some(i) if b.insts[i].op.effect() == Effect::Pure || b.insts[i].op == Op::Call => {
                    if b.insts[i].op == Op::Call {
                        gives[FuncId(b.insts[i].data)] = true;
                    }
                    waiting.extend(b.args(i).iter().filter_map(|a| a.as_value()));
                }
                _ => {}
            }
        }
        for (k, p) in b.params().iter().enumerate() {
            wanted[f][k] = seen[p];
        }
    }
    let takes = |f: FuncId| wanted[f].iter().any(|w| *w);
    m.funcs.ids().map(|f| gives[f] || takes(f)).collect()
}

/// Moves the orders of atomic instructions from the operands to `data`, where emitters look for them.
///
/// Gives `None` when an order is not known or the target does not have it. An instruction with a weaker order would be wrong.
pub fn settle_orders(
    m: &mut Module<Mono>,
    used: &[FuncId],
    platform: &Platform,
    diags: &mut Diags,
) -> Option<()> {
    let before = diags.errors();
    let lang = platform.lang;
    for &f in used {
        let b = &mut m.funcs[f].body;
        for k in 0..b.order.len() {
            let id = b.order.as_slice()[k];
            let i = b.insts[id];
            if !matches!(i.op, Op::Atomic | Op::TexAtomic) {
                continue;
            }
            let place = place_operands(&m.types, b, id);
            let orders = literal_operands(&i, b.args(id), place);
            let orders: List<Val> = b.args(id)[orders].iter().copied().collect();
            for (k, v) in orders.iter().enumerate() {
                let place = Span::at(i.loc, 1);
                let known = v.as_const().and_then(|c| match m.consts.get(c) {
                    Const::Scalar(_, n) => Some(Order::from_bits(*n as u32)),
                    _ => None,
                });
                let Some(order) = known else {
                    diags.push(
                        Diag::error(40012, place, "expected a compile-time constant")
                            .help("name the memory order here, like `MemoryOrder.Acquire`"),
                    );
                    continue;
                };
                let has = match lang {
                    Lang::Metal => true,
                    // Vulkan does not allow the strongest one.
                    Lang::Spirv => order != Order::Sequential,
                    _ => order == Order::Relaxed,
                };
                if !has {
                    let what = text!(
                        "atomic operations with the memory order `{}` in {}",
                        order.name(),
                        lang.name()
                    );
                    diags.push(
                        Diag::unsupported(place, what)
                            .help("use `MemoryOrder.Relaxed` with a barrier"),
                    );
                }
                b.insts[id].data = Atomic::with_order(b.insts[id].data, k, order);
            }
            let args = &mut b.insts[id].args;
            *args = Range::new(args.start, args.end - orders.len() as u32);
        }
    }
    (diags.errors() == before).then_some(())
}
