//! Finds writes through `ref` accessors that change a value that cannot be changed.
//!
//! What a `ref` gives can be a part of `this`, and then a write there changes the value that has the accessor.
//! Programs leave out `[mutating]` at such accessors, so only the body tells.
//! That is why the writes to values that cannot be changed are collected first, and judged when all bodies are known.

use crate::Bodies;
use crate::body::{GenericFunc, callee_of};
use slag_base::{Diag, List, Loc, Map, Name, Set, Span, text};
use slag_ir::{Op, Sym, TermId};
use slag_sema::{Kind, NodeId, NodeKind, Res, Tree, World};

/// A write to what a `ref` accessor without `[mutating]` gives.
#[derive(Clone, Copy, Debug)]
pub struct Write {
    pub accessor: Sym,
    /// The value that has the accessor. It cannot be changed.
    pub value: Span,
    pub holder: Holder,
    /// Where the accessor is named.
    pub at: Loc,
}

/// What a value that cannot be changed is a part of.
#[derive(Clone, Copy, Debug)]
pub enum Holder {
    This,
    Variable(Name, Span),
    /// Something that is no variable, as the result of a call.
    Other,
}

impl Holder {
    pub fn of(w: &World, t: &Tree, n: NodeId) -> Holder {
        match t.nodes[t.root_of(w, n)].kind {
            NodeKind::This => Holder::This,
            NodeKind::Local(l) => Holder::Variable(t.locals[l].name, t.locals[l].span),
            _ => Holder::Other,
        }
    }
}

impl Bodies {
    /// Judges the writes in all functions so far.
    ///
    /// A write to what a requirement gives stays open, because a later module can have a member that fulfils it.
    pub fn check_writes(&mut self, w: &mut World) -> Res<()> {
        let mut known = Map::new();
        let mut rest = List::new();
        let mut at = 0;
        while let Some(&(f, write)) = self.writes.get(at) {
            at += 1;
            if !self.gives_part(w, write.accessor, &mut known)? {
                rest.push((f, write));
                continue;
            }
            let member = members_of(w, write.accessor)
                .into_iter()
                .find(|m| known.get(m) == Some(&true));
            let what = "this value cannot be changed, and the 'ref' here gives a part of it";
            let mut d = Diag::error(30011, write.value, what).token(w.sources.word_at(write.at));
            for a in [Some(write.accessor), member].into_iter().flatten() {
                let why = match a == write.accessor && member.is_some() {
                    true => "whatever has this accessor can give a part of 'this'",
                    false => "this gives a part of 'this'",
                };
                d = d.note(w.syms[a].span, why);
            }
            w.diags.push(match write.holder {
                Holder::This => {
                    let what = match w.syms[f].kind.is_accessor() {
                        true => "accessor",
                        false => "function",
                    };
                    d.help(text!(
                        "mark the {what} with [mutating] if it should change its value"
                    ))
                }
                Holder::Variable(name, at) => {
                    let name = text!("{}", w.name(name));
                    d.note(at, text!("'{name}' is declared here and cannot be changed"))
                }
                Holder::Other => d.help("copy the value into a variable first"),
            });
        }
        self.writes = rest;
        Ok(())
    }
    /// Whether a `ref` accessor gives a part of the value that it belongs to.
    fn gives_part(&mut self, w: &mut World, a: Sym, known: &mut Map<Sym, bool>) -> Res<bool> {
        if let Some(&is_part) = known.get(&a) {
            return Ok(is_part);
        }
        // Accessors can give what other accessors give, in circles too.
        let mut ways: Map<Sym, List<List<Sym>>> = Map::new();
        let mut open = List::from([a]);
        while let Some(next) = open.pop() {
            if ways.contains_key(&next) {
                continue;
            }
            let mut found = match self.get(w, next)? {
                Some(f) => ways_to_this(w, &f),
                None => List::new(),
            };
            found.extend(members_of(w, next).into_iter().map(|m| List::from([m])));
            open.extend(found.iter().flat_map(|through| through.iter().copied()));
            ways.insert(next, found);
        }
        let mut parts: Set<Sym> = Set::new();
        loop {
            let before = parts.len();
            // Those that others lead to come last, so one round is enough for a chain.
            for (&next, found) in ways.iter().rev() {
                let is_part = |through: &List<Sym>| through.iter().all(|a| parts.contains(a));
                if found.iter().any(is_part) {
                    parts.insert(next);
                }
            }
            if parts.len() == before {
                break;
            }
        }
        for &next in ways.keys() {
            known.insert(next, parts.contains(&next));
        }
        Ok(parts.contains(&a))
    }
}

/// The `ref` accessors of all members that fulfil the requirement with this one.
fn members_of(w: &World, a: Sym) -> List<Sym> {
    let r = w.syms[a].parent;
    let all = w.given_by_ref.iter().filter(|(_, of)| *of == r);
    all.filter_map(|&(m, _)| w.accessor(m, Kind::RefGet))
        .collect()
}

/// The places that a `ref` accessor returns and that are parts of its first parameter.
///
/// Each comes with the accessors that it goes through. It is only such a part if each of them gives a part of its own value.
fn ways_to_this(w: &World, f: &GenericFunc) -> List<List<Sym>> {
    let body = &f.body;
    let made = body.definitions();
    let mut ways = List::new();
    for (id, _) in body.insts.iter().filter(|(_, i)| i.op == Op::Return) {
        let mut through = List::new();
        let mut at = body.args(id).first().and_then(|v| v.as_value());
        while let Some(v) = at {
            let Some(by) = made[v] else {
                if Some(v) == body.params().iter().next() {
                    ways.push(core::mem::take(&mut through));
                }
                break;
            };
            let i = &body.insts[by];
            match i.op {
                Op::FieldPtr | Op::ElemPtr | Op::PtrCast => {}
                Op::Call => {
                    let callee = callee_of(w, TermId(i.data));
                    if w.syms[callee].kind != Kind::RefGet {
                        break;
                    }
                    through.push(callee);
                }
                _ => break,
            }
            at = body.args(by).first().and_then(|v| v.as_value());
        }
    }
    ways
}
