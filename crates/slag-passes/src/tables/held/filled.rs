//! Follows what a program leaves in a variable that it fills part by part.
//!
//! **A variable with a constant in each part holds a constant.**
//! `k[0] = A; k[1] = B;` makes a list that stands nowhere in the source, and the program may search it like any other table.
//! The compilers behind the output see that too.
//! Apple's one then makes a table by itself, and reads wrong numbers from it when the rows are small or when nothing ever fills the first one.
//! It makes none as soon as a part comes from elsewhere, so only constants have to be kept from it.
//!
//! What the program never fills is undefined, and counts as zero here.

use super::{Finder, Held, MOST_REPEATED};
use crate::facts::{Facts, Tables};
use crate::tables::extent;
use slag_base::{List, Map, Set};
use slag_ir::*;

/// What is in a variable behind a store.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Left {
    /// This constant, until the next store.
    Whole(ConstId),
    /// Something at which nobody looks before the next store.
    Unseen,
}

/// What a variable or a part of it holds.
enum Content {
    Whole(ConstId),
    /// The program has stored something further inside.
    Parts(List<Content>),
}

/// What is known about a variable at one point of the program.
struct Now {
    /// Nothing is known where ways with different contents meet, and behind a store of something that is no constant.
    content: Option<Content>,
    /// The last store, if nobody has looked since.
    last: Option<InstId>,
}

/// The variables that a construct uses, and whether it stores something in them.
type Uses = Map<ValueId, bool>;

struct Filler<'a, 'b> {
    t: &'a mut Tables<'b>,
    b: &'a Body<Mono>,
    held: &'a Held,
    finder: &'a mut Finder,
    used: &'a Map<InstId, Uses>,
    now: Map<ValueId, Now>,
    /// What the variables hold at the jumps that lead to one place: behind a construct, between two rounds of a loop, or to the next case.
    met: Map<(InstId, Op), Map<ValueId, Option<ConstId>>>,
    left: Map<InstId, (ValueId, Left)>,
    /// All constants that a variable holds at some time, and for how many numbers of a table they count.
    seen: Map<ValueId, (Set<ConstId>, u64)>,
    /// The variables that hold something else as well.
    lost: Set<ValueId>,
}

/// Finds what is left in these variables behind each store. Those that also hold something else than constants are left out.
///
/// The program may do nothing with their addresses but load and store.
pub fn contents(
    t: &mut Tables,
    b: &Body<Mono>,
    held: &Held,
    finder: &mut Finder,
    vars: &Set<ValueId>,
) -> Map<InstId, Left> {
    let mut now: Map<ValueId, Now> = Map::new();
    for &v in vars.iter() {
        let ty = Facts::<Mono>::pointee(t, b.values[v]);
        // So a constant of the whole variable is never longer than the longest table that repeats others.
        if finder.kind(t, ty).is_plain && extent(t, ty, &mut finder.extents).parts <= MOST_REPEATED
        {
            let (content, last) = (None, None);
            now.insert(v, Now { content, last });
        }
    }
    if now.is_empty() {
        return Map::new();
    }
    let mut used = Map::new();
    uses(b, held, &now, b.root, &mut used);
    let mut f = Filler {
        t,
        b,
        held,
        finder,
        used: &used,
        now,
        met: Map::new(),
        left: Map::new(),
        seen: Map::new(),
        lost: Set::new(),
    };
    f.region(b.root);
    let kept = f.left.iter().filter(|(_, (v, _))| !f.lost.contains(v));
    kept.map(|(&id, &(_, left))| (id, left)).collect()
}

/// Finds the variables that each construct in a region uses, and those of the region. Outside of it nobody can use what it declares.
fn uses(
    b: &Body<Mono>,
    held: &Held,
    vars: &Map<ValueId, Now>,
    r: RegionId,
    used: &mut Map<InstId, Uses>,
) -> Uses {
    let mut all: Uses = Map::new();
    let mut own: Set<ValueId> = Set::new();
    for &id in b.insts_of(r) {
        let i = &b.insts[id];
        if i.op == Op::Var {
            own.insert(i.results.at(0));
        }
        let is_stored = matches!(i.op, Op::Store | Op::StoreSwizzle);
        for v in b.args(id).iter().filter_map(|&a| held.local(a)) {
            if vars.contains_key(&v) {
                *all.get_or_insert_with(v, || false) |= is_stored;
            }
        }
        if i.op.has_regions() {
            let mut inside: Uses = Map::new();
            for r in i.regions.iter() {
                for (&v, is_stored) in uses(b, held, vars, r, used).iter() {
                    *inside.get_or_insert_with(v, || false) |= is_stored;
                    *all.get_or_insert_with(v, || false) |= is_stored;
                }
            }
            used.insert(id, inside);
        }
    }
    let outer = all.iter().filter(|(v, _)| !own.contains(*v));
    outer.map(|(&v, &is_stored)| (v, is_stored)).collect()
}

impl Filler<'_, '_> {
    fn region(&mut self, r: RegionId) {
        let b = self.b;
        for &id in b.insts_of(r) {
            let i = &b.insts[id];
            match i.op {
                op if op.has_regions() => self.construct(id),
                Op::Break | Op::Continue | Op::Next => self.meet(InstId(i.data), i.op),
                Op::Var if self.now.contains_key(&i.results.at(0)) => {
                    let v = i.results.at(0);
                    let zero = self.zero(v);
                    self.set(v, Some(zero));
                }
                // To find a place in a variable is not to look at it.
                Op::FieldPtr | Op::ElemPtr => {}
                Op::Store | Op::StoreSwizzle => {
                    if let Some(v) = self.variable(b.args(id)[0])
                        && self.store(v, id).is_none()
                    {
                        self.lose(v);
                    }
                }
                _ => {
                    for &a in b.args(id) {
                        if let Some(v) = self.variable(a) {
                            self.look(v);
                        }
                    }
                }
            }
        }
    }
    fn construct(&mut self, id: InstId) {
        let i = &self.b.insts[id];
        let mut before: Map<ValueId, Option<ConstId>> = Map::new();
        for (&v, &is_stored) in self.used[&id].iter() {
            self.look(v);
            // Later rounds begin with what the ones before have left.
            let is_known = i.op != Op::Loop || !is_stored;
            before.insert(v, self.holds(v).filter(|_| is_known));
        }
        for (k, r) in i.regions.iter().enumerate() {
            match i.op {
                Op::Loop if k == 1 => self.arrive(id, Op::Continue, None),
                Op::Switch => self.arrive(id, Op::Fallthrough, Some(&before)),
                _ => before.iter().for_each(|(&v, &k)| self.set(v, k)),
            }
            self.region(r);
            let end = self.b.terminator(r).map(|end| self.b.insts[end].op);
            if end == Some(Op::Fallthrough) {
                self.meet(id, Op::Fallthrough);
            }
        }
        self.arrive(id, Op::Break, None);
    }
    /// Notes what the variables hold where the program jumps to another place.
    fn meet(&mut self, to: InstId, op: Op) {
        for &v in self.used[&to].keys() {
            self.look(v);
            let holds = self.holds(v);
            let met = self.met.get_or_insert_with((to, op), Map::new);
            let same = met.get_or_insert_with(v, || holds);
            *same = same.filter(|_| *same == holds);
        }
    }
    /// Goes on at a place to which jumps lead, and perhaps another way.
    fn arrive(&mut self, id: InstId, op: Op, other: Option<&Map<ValueId, Option<ConstId>>>) {
        let met = self.met.get_mut(&(id, op));
        let met = met.map(core::mem::take).unwrap_or_default();
        for v in self.used[&id].keys() {
            let holds = match (met.get(v), other.map(|o| o[v])) {
                (Some(&a), Some(b)) => a.filter(|_| a == b),
                (Some(&a), None) | (None, Some(a)) => a,
                (None, None) => None,
            };
            self.set(*v, holds);
        }
    }

    fn variable(&self, at: Val) -> Option<ValueId> {
        let v = self.held.local(at)?;
        (self.now.contains_key(&v) && !self.lost.contains(&v)).then_some(v)
    }
    fn ty(&mut self, v: ValueId) -> TypeId {
        Facts::<Mono>::pointee(self.t, self.b.values[v])
    }
    /// What counts as the content of a variable as long as it is undefined.
    fn zero(&mut self, v: ValueId) -> ConstId {
        let ty = self.ty(v);
        self.t.consts.add(Const::Zero(ty))
    }
    fn set(&mut self, v: ValueId, holds: Option<ConstId>) {
        let content = holds.map(Content::Whole);
        self.now.insert(
            v,
            Now {
                content,
                last: None,
            },
        );
    }
    /// The constant that a variable is, right after somebody has looked at it.
    fn holds(&self, v: ValueId) -> Option<ConstId> {
        match self.now[&v].content {
            Some(Content::Whole(k)) => Some(k),
            _ => None,
        }
    }
    fn lose(&mut self, v: ValueId) {
        if self.lost.insert(v)
            && let Some((_, spent)) = self.seen.get(&v)
        {
            self.finder.repeated += spent;
        }
    }
    /// Notes that somebody looks at a variable.
    fn look(&mut self, v: ValueId) {
        let now = self.now.get_mut(&v).expect("all variables are known");
        let (Some(last), false) = (now.last.take(), self.lost.contains(&v)) else {
            return;
        };
        let content = now.content.take();
        let ty = self.ty(v);
        let whole = content.and_then(|c| self.close(c, ty));
        let Some(k) = whole.filter(|&k| self.has_room(v, k)) else {
            self.lose(v);
            return;
        };
        self.set(v, Some(k));
        self.left.insert(last, (v, Left::Whole(k)));
    }
    /// Whether a table may hold this constant too. One that is there already takes no room.
    fn has_room(&mut self, v: ValueId, k: ConstId) -> bool {
        let ty = self.ty(v);
        let numbers = extent(self.t, ty, &mut self.finder.extents).parts;
        let (seen, spent) = self.seen.get_or_insert_with(v, || (Set::new(), 0));
        if !seen.insert(k) || seen.len() == 1 {
            return true;
        }
        let Some(rest) = self.finder.repeated.checked_sub(numbers) else {
            return false;
        };
        self.finder.repeated = rest;
        *spent += numbers;
        true
    }

    /// Follows a store. Gives `None` if nobody knows what the variable holds then.
    fn store(&mut self, v: ValueId, id: InstId) -> Option<()> {
        let (i, args) = (&self.b.insts[id], self.b.args(id));
        let mut way = Held::known_way(self.t, self.b, &self.held.defs, args[0])?;
        let is_known = |k: ConstId| {
            matches!(
                self.t.consts.get(k),
                Const::Scalar(..) | Const::Composite(..) | Const::Zero(_) | Const::Undef(_)
            )
        };
        let x = args[1].as_const().filter(|&k| is_known(k));
        let is_undef = Facts::<Mono>::is_undef(self.t, args[1]);
        if way.is_empty() && i.op == Op::Store {
            let x = if is_undef { Some(self.zero(v)) } else { x };
            self.set(v, x);
            // Anything else may still be what another variable holds.
            if x.is_some() {
                self.now.get_mut(&v)?.last = Some(id);
                self.left.insert(id, (v, Left::Unseen));
            }
            return Some(());
        }
        let x = x?;
        self.left.insert(id, (v, Left::Unseen));
        // What was there before is as good as something undefined.
        if is_undef {
            return Some(());
        }
        let ty = self.ty(v);
        let mut content = self.now.get_mut(&v)?.content.take()?;
        if i.op == Op::Store {
            self.put(&mut content, ty, &way, x)?;
        } else {
            let mask = Swizzle(i.data);
            for (k, component) in mask.iter().enumerate() {
                let x = match mask.len() {
                    1 => x,
                    _ => fold::part(self.t, x, k as u32)?,
                };
                way.push(component);
                self.put(&mut content, ty, &way, x)?;
                way.pop();
            }
        }
        let (content, last) = (Some(content), Some(id));
        self.now.insert(v, Now { content, last });
        Some(())
    }
    /// Replaces a part, and takes everything around it apart.
    fn put(&mut self, at: &mut Content, ty: TypeId, way: &[u32], x: ConstId) -> Option<()> {
        let Some((&n, rest)) = way.split_first() else {
            *at = Content::Whole(x);
            return Some(());
        };
        if let Content::Whole(k) = *at {
            let mut parts = List::new();
            while fold::part_type(self.t, ty, parts.len() as u32).is_some() {
                let part = fold::part(self.t, k, parts.len() as u32)?;
                parts.push(Content::Whole(part));
            }
            self.pay(parts.len())?;
            *at = Content::Parts(parts);
        }
        let Content::Parts(parts) = at else {
            return None;
        };
        let ty = fold::part_type(self.t, ty, n)?;
        self.put(parts.get_mut(n as usize)?, ty, rest, x)
    }
    /// Makes one constant of all parts.
    fn close(&mut self, content: Content, ty: TypeId) -> Option<ConstId> {
        let parts = match content {
            Content::Whole(k) => return Some(k),
            Content::Parts(parts) => parts,
        };
        self.pay(parts.len())?;
        let mut all: List<Val> = List::new();
        for (n, part) in parts.into_iter().enumerate() {
            let ty = fold::part_type(self.t, ty, n as u32)?;
            all.push(Val::constant(self.close(part, ty)?));
        }
        let is_zero = |v: &Val| {
            let k = v.as_const().map(|k| self.t.consts.get(k));
            matches!(k, Some(Const::Zero(_) | Const::Scalar(_, 0)))
        };
        if all.iter().all(is_zero) {
            return Some(self.t.consts.add(Const::Zero(ty)));
        }
        fold::instruction(self.t, Op::Make, 0, &all, ty)?.as_const()
    }
    /// Each part that is looked at counts, so that no program makes this slow.
    fn pay(&mut self, parts: usize) -> Option<()> {
        self.finder.room = self.finder.room.checked_sub(parts as u64)?;
        Some(())
    }
}
