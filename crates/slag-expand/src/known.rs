//! Finds the values of interfaces whose type is known inside of a function, so that nothing has to be chosen for them.

use crate::func::{Copying, Replace};
use slag_base::{List, Map, Table};
use slag_ir::*;
use slag_sema::World;

type Defs = Table<ValueId, Option<InstId>>;

/// How often the search starts again with what it has found. Each time can only find out about values that come from others.
const ROUNDS: usize = 4;
/// How often facts go through a function until they have to be stable.
const PASSES: usize = 8;

/// What is inside of a value of an interface, or of a local variable for one.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Fact {
    /// Always this type, with the proof that it conforms.
    One(TermId, TermId),
    Many,
}

#[derive(Default)]
pub(crate) struct Known {
    facts: Map<ValueId, Fact>,
    /// For the number of an opened value, its type and the proof.
    opened: Map<u32, (TermId, TermId)>,
    /// Variables that never get a value, and what is read from them.
    empty: Map<ValueId, ()>,
    /// Boxes and variables for them of which only the inside is ever used, with the type of that.
    plain: Map<ValueId, TermId>,
}

impl Known {
    /// Puts the types that are known in place of opened ones.
    pub fn replace(&self, w: &mut World, t: TermId) -> slag_sema::Res<TermId> {
        if self.opened.is_empty() || !w.terms.has_opened(t) {
            return Ok(t);
        }
        w.replace_opened(
            t,
            &mut |w, id, interface, proof| match self.opened.get(&id) {
                Some(&(_, p)) if proof => p,
                Some(&(ty, _)) => ty,
                None => w.terms.add(Term::Opened {
                    id,
                    interface,
                    proof,
                }),
            },
        )
    }
    /// The type inside of a box.
    pub fn inside(&self, v: Val) -> Option<TermId> {
        match self.facts.get(&value_of(v)?)? {
            Fact::One(ty, _) => Some(*ty),
            Fact::Many => None,
        }
    }
    /// The type of what stands in for a box, when there is no box.
    pub fn plain(&self, v: ValueId) -> Option<TermId> {
        self.plain.get(&v).copied()
    }
    /// Whether a box comes from a variable that nothing writes to.
    pub fn is_empty(&self, v: Val) -> bool {
        value_of(v).is_some_and(|v| self.empty.contains_key(&v))
    }
    pub fn is_plain(&self, v: Val) -> bool {
        value_of(v).is_some_and(|v| self.plain.contains_key(&v))
    }
    /// Notes one more thing that a value can be. Gives whether that is news.
    fn join(&mut self, v: ValueId, new: Option<Fact>) -> bool {
        let Some(new) = new else {
            return false;
        };
        match self.facts.get(&v) {
            None => {
                self.facts.insert(v, new);
                true
            }
            Some(&old) if old == new || old == Fact::Many => false,
            Some(_) => {
                self.facts.insert(v, Fact::Many);
                true
            }
        }
    }
}

fn value_of(v: Val) -> Option<ValueId> {
    match v.operand::<TermId>() {
        Operand::Value(v) => Some(v),
        Operand::Const(_) => None,
    }
}

impl Replace<'_> {
    /// Looks for boxes whose type is known, before the function is copied.
    pub(crate) fn find_known(&mut self, c: &Copying<'_>) {
        let defs = c.src.definitions();
        let looks = |op| matches!(op, Op::OpenDyn | Op::IsDyn | Op::AsType);
        if !c.src.insts.iter().any(|(_, i)| looks(i.op)) {
            return;
        }
        for _ in 0..ROUNDS {
            let Some(facts) = self.facts(c, &defs) else {
                // What an earlier round has found stays true.
                if self.known.facts.is_empty() {
                    return;
                }
                break;
            };
            self.known.facts = facts;
            let opened = self.opened_types(c);
            // More types can only be found with more of them known.
            if opened.len() == self.known.opened.len() {
                break;
            }
            self.known.opened = opened;
        }
        self.find_plain(c);
        for (id, i) in c.src.insts.iter() {
            let from = c
                .src
                .args(id)
                .first()
                .is_some_and(|&a| self.known.is_empty(a));
            let is_empty = i.op == Op::Var || i.op == Op::Load && from;
            if is_empty && !self.known.facts.contains_key(&i.results.at(0)) {
                self.known.empty.insert(i.results.at(0), ());
            }
        }
    }
    /// What is inside of each box, with the opened types of which something is known already. `None` when it is too much to follow.
    fn facts(&mut self, c: &Copying<'_>, defs: &Defs) -> Option<Map<ValueId, Fact>> {
        let mut found = Known::default();
        let is_var = |v: ValueId| defs[v].is_some_and(|d| c.src.insts[d].op == Op::Var);
        for _ in 0..PASSES {
            let mut news = false;
            for (id, i) in c.src.insts.iter() {
                self.w.meter.work(1);
                let args = c.src.args(id);
                match i.op {
                    Op::MakeDyn => {
                        let ty = self.term_of(c, args[0]);
                        let proof = self.fill(TermId(i.data));
                        let terms = &self.w.terms;
                        // In an `expand` it is another type for each element.
                        let open = [ty, proof]
                            .iter()
                            .any(|&t| terms.has_opened(t) || terms.has_each(t));
                        let is_box = matches!(terms.get(ty), Term::Dyn(_));
                        let fact = match open || is_box {
                            true => Fact::Many,
                            false => Fact::One(ty, proof),
                        };
                        news |= found.join(i.results.at(0), Some(fact));
                    }
                    Op::Load => {
                        // Something else than this function can write to every other address.
                        let fact = match value_of(args[0]) {
                            Some(v) if is_var(v) => found.facts.get(&v).copied(),
                            _ => Some(Fact::Many),
                        };
                        news |= found.join(i.results.at(0), fact);
                    }
                    Op::Store => {
                        let fact = match value_of(args[1]) {
                            Some(v) if is_followed(c, defs, v) => found.facts.get(&v).copied(),
                            _ => Some(Fact::Many),
                        };
                        if let Some(to) = value_of(args[0]) {
                            news |= found.join(to, fact);
                        }
                        if let Some(v) = value_of(args[1]) {
                            news |= !is_followed(c, defs, v) && found.join(v, Some(Fact::Many));
                        }
                    }
                    // Whoever gets the address of a variable can write anything to it.
                    _ => {
                        for v in args.iter().filter_map(|&a| value_of(a)) {
                            news |= is_var(v) && found.join(v, Some(Fact::Many));
                        }
                    }
                }
            }
            if !news {
                return Some(found.facts);
            }
        }
        None
    }
    fn opened_types(&mut self, c: &Copying<'_>) -> Map<u32, (TermId, TermId)> {
        let mut all: Map<u32, Fact> = Map::new();
        for (id, i) in c.src.insts.iter().filter(|(_, i)| i.op == Op::OpenDyn) {
            let r = self.w.fill(c.src.values[i.results.at(0)], self.args);
            let t = self.caught(r).unwrap_or(TermId::ERROR);
            let Term::Opened { id: number, .. } = self.w.terms.get(t) else {
                continue;
            };
            let fact = value_of(c.src.args(id)[0]).and_then(|v| self.known.facts.get(&v));
            let fact = fact.copied().unwrap_or(Fact::Many);
            // Different parts of a function can use the same number.
            let same = all.get(&number).is_none_or(|&f| f == fact);
            all.insert(number, if same { fact } else { Fact::Many });
        }
        let one = |(&n, &f): (&u32, &Fact)| match f {
            Fact::One(ty, proof) => Some((n, (ty, proof))),
            Fact::Many => None,
        };
        all.iter().filter_map(one).collect()
    }
    /// Finds the boxes that nobody needs, because only what is inside is used.
    fn find_plain(&mut self, c: &Copying<'_>) {
        let mut plain: Map<ValueId, TermId> = Map::new();
        for (_, i) in c.src.insts.iter() {
            if matches!(i.op, Op::MakeDyn | Op::Load | Op::Var)
                && let Some(&Fact::One(ty, _)) = self.known.facts.get(&i.results.at(0))
            {
                plain.insert(i.results.at(0), ty);
            }
        }
        loop {
            let mut boxed: List<ValueId> = List::new();
            for (id, i) in c.src.insts.iter() {
                self.w.meter.work(1);
                let args: List<Option<ValueId>> =
                    c.src.args(id).iter().map(|&a| value_of(a)).collect();
                let is_plain = |v: Option<ValueId>| v.is_some_and(|v| plain.contains_key(&v));
                let all = args.iter().flatten().copied();
                match i.op {
                    Op::OpenDyn => {
                        let r = self.w.fill(c.src.values[i.results.at(0)], self.args);
                        let t = self.caught(r).unwrap_or(TermId::ERROR);
                        let t = self.fill(t);
                        if self.w.terms.has_opened(t) {
                            boxed.extend(all);
                        }
                    }
                    Op::IsDyn | Op::AsType => {
                        let ty = match i.op {
                            Op::IsDyn => self.fill(TermId(i.data)),
                            _ => self.term_of(c, Val::value(i.results.at(0))),
                        };
                        if self.w.terms.has_opened(ty) {
                            boxed.extend(all);
                        }
                    }
                    Op::Load if !is_plain(args[0]) => boxed.push(i.results.at(0)),
                    Op::Load if !plain.contains_key(&i.results.at(0)) => boxed.extend(all),
                    Op::Load => {}
                    Op::Store if is_plain(args[0]) && is_plain(args[1]) => {}
                    _ => boxed.extend(all),
                }
            }
            let boxed: Map<ValueId, ()> = boxed.into_iter().map(|v| (v, ())).collect();
            let before = plain.len();
            plain = plain
                .iter()
                .filter(|(v, _)| !boxed.contains_key(v))
                .map(|(&v, &t)| (v, t))
                .collect();
            if plain.len() == before {
                break;
            }
        }
        self.known.plain = plain;
    }
    /// Copies an instruction that handles a box of which only the inside is used. `false` when it is another one.
    pub(crate) fn without_box(&mut self, c: &mut Copying<'_>, id: InstId) -> bool {
        let i = c.src.insts[id];
        let Some(ty) = i.results.first().and_then(|r| self.known.plain(r)) else {
            return false;
        };
        let ty = Edit::<Generic, Mono>::ty(self, ty);
        let new = match i.op {
            Op::Var => {
                let to = self.x.module.types.ptr(ty, Space::Local);
                let var = c.out.emit(Op::Var, i.data, &[], &[to]);
                c.out.set_flags(var, i.flags);
                c.out.result(var, 0)
            }
            Op::Load => {
                let from = c.val(c.src.args(id)[0], self);
                c.out.val(Op::Load, i.data, &[from], ty)
            }
            _ => c.val(c.src.args(id)[0], self),
        };
        self.instead(c, id, new);
        true
    }
}

/// Whether the facts say what is in a value.
fn is_followed(c: &Copying<'_>, defs: &Defs, v: ValueId) -> bool {
    defs[v].is_some_and(|d| matches!(c.src.insts[d].op, Op::MakeDyn | Op::Load))
}
