//! Conditions of `static_assert` that no constant gives directly.
//!
//! The condition may use variables, and functions that the source wants in the place of their calls.
//! What it is then comes out when the program is simplified.
//! That happens on a copy, so the program itself is the same as without the assertion.

use crate::legalize::clean_all;
use crate::{Calls, calls, unroll};
use slag_base::{Diags, List, Names, Set};
use slag_ir::*;

/// What is known about one assertion.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// Also when the program never gets there.
    Holds,
    Fails,
    Unknown,
}

/// Finds out what the conditions are.
///
/// Each function in `asked` stands for one assertion. The program calls it with the condition where the assertion was.
/// Where `must_be_known` says no, a condition that stays unknown counts as one that holds.
/// When a loop or a call that cannot be written out keeps a condition from being known, `messages` gets that reason, and the assertion counts as unknown no longer.
pub fn outcomes(
    m: &Module<Mono>,
    asked: &[FuncId],
    must_be_known: &[bool],
    room: &mut Room,
    names: &Names,
    messages: &mut Diags,
) -> List<Outcome> {
    let mut m = m.clone();
    let Some(order) = calls::callees_first(&m, names, &mut Diags::new()) else {
        // The interpreter runs functions that call themselves, and for other targets this is said later.
        let all: List<FuncId> = m.funcs.ids().collect();
        clean_all(&mut m, &all, Calls::All);
        return judged(&m, &all, asked, must_be_known);
    };
    let mut reasons = Diags::new();
    let order = simplify(&mut m, &order, room, names, &mut reasons).unwrap_or(order);
    let mut out = judged(&m, &order, asked, must_be_known);
    if out.contains(&Outcome::Unknown)
        && unroll::unroll(&mut m, &order, room, &mut reasons) == Some(true)
    {
        clean_all(&mut m, &order, Calls::All);
        out = judged(&m, &order, asked, must_be_known);
    }
    if reasons.has_errors() && out.contains(&Outcome::Unknown) {
        for o in out.iter_mut().filter(|o| **o == Outcome::Unknown) {
            *o = Outcome::Holds;
        }
        messages.append(&mut reasons);
    }
    out
}

/// Gives the functions that are left, or `None` when there are too many calls for their place.
fn simplify(
    m: &mut Module<Mono>,
    order: &[FuncId],
    room: &mut Room,
    names: &Names,
    reasons: &mut Diags,
) -> Option<List<FuncId>> {
    calls::copy_arguments(m);
    // The functions that stand for the assertions do nothing, but their calls have to stay.
    clean_all(m, order, Calls::All);
    // What only gives a constant, such as the value that a variable starts with, is known without its call.
    // The functions of the assertions are as short, but they have no result.
    let is_constant = |m: &Module<Mono>, f: &Func<Mono>| {
        f.body.order.len() == 1 && m.types.get(f.result) != Type::Void
    };
    calls::inline(m, order, room, reasons, |m, f| {
        let f = &m.funcs[f];
        f.inline == Inline::Always || is_constant(m, f)
    })?;
    let order = calls::callees_first(m, names, reasons)?;
    clean_all(m, &order, Calls::All);
    Some(order)
}

fn judged(
    m: &Module<Mono>,
    order: &[FuncId],
    asked: &[FuncId],
    must_be_known: &[bool],
) -> List<Outcome> {
    let mut out: List<Outcome> = asked.iter().map(|_| Outcome::Holds).collect();
    for &f in order {
        let b = &m.funcs[f].body;
        for id in b.walk() {
            let i = &b.insts[id];
            let Some(k) = asked.iter().position(|a| i.op == Op::Call && a.0 == i.data) else {
                continue;
            };
            let known = b.args(id)[0].as_const().map(|c| m.consts.get(c));
            out[k] = match known {
                Some(Const::Scalar(_, n)) if *n != 0 => continue,
                Some(Const::Scalar(..) | Const::Zero(_)) => Outcome::Fails,
                _ if out[k] == Outcome::Fails => continue,
                _ if !must_be_known[k] => continue,
                _ => Outcome::Unknown,
            };
        }
    }
    out
}

/// Takes the calls out of the program.
pub fn remove(m: &mut Module<Mono>, asked: &[FuncId]) {
    let asked: Set<FuncId> = asked.iter().copied().collect();
    let is_meant = |i: &Inst| i.op == Op::Call && asked.contains(&FuncId(i.data));
    let with: List<FuncId> = m
        .funcs
        .iter()
        .filter(|(_, f)| {
            f.body
                .order
                .as_slice()
                .iter()
                .any(|&i| is_meant(&f.body.insts[i]))
        })
        .map(|(f, _)| f)
        .collect();
    for f in with {
        m.funcs[f].body = Copier::run(&m.funcs[f].body, &mut Without(&asked));
    }
}

struct Without<'a>(&'a Set<FuncId>);

impl Edit<Mono, Mono> for Without<'_> {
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
        let i = &c.src.insts[id];
        i.op == Op::Call && self.0.contains(&FuncId(i.data))
    }
}
