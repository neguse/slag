//! Loops that the source wants written out, with `[ForceUnroll]`, and loops that never run.
//!
//! What a round does can depend on its number in ways that targets allow only for constants, such as the offset of a texture lookup.
//! So the rounds are copied one after the other. In each copy the number is known, and with it the ways that this round takes.
//! Of a loop that never runs this leaves nothing. Its body often holds what is only right for lists that are not empty.

use crate::facts::{Facts, Tables, split};
use crate::reduce;
use slag_base::{Diag, Diags, Id, List, Loc, Map, Range, Set, Span, Table, text};
use slag_ir::*;

/// How many rounds a loop may have when the source gives no number.
const ROUNDS: u32 = 4096;
/// How many instructions the rounds of a whole program may take. Loops inside each other multiply their rounds.
const SIZE: usize = 1 << 20;

/// Writes out the marked loops whose rounds are known in the function itself, whatever its callers give. Gives whether there were any.
///
/// The other loops stay marked for [`unroll`]. Only the first loops tell which mistakes are in a function, and which are in a call of it.
pub fn unroll_known(m: &mut Module<Mono>, order: &[FuncId], space: &Room) -> bool {
    let (mut t, funcs) = split(m);
    let mut any = false;
    let mut room = space.insts(SIZE);
    for &f in order {
        let b = &funcs[f].body;
        let idle = idle_loops(&mut t, b);
        let mut all = marked_loops(b);
        for &id in idle.iter() {
            all.insert(id);
        }
        // A marked loop that only a call decides does not keep the others.
        for loops in [&all, &idle] {
            if loops.is_empty() {
                continue;
            }
            let mut edit = Unroll::new(&mut t, b, loops, room);
            let new = Copier::run(b, &mut edit);
            if edit.failed.is_empty() {
                room = room.saturating_sub(new.insts.len().saturating_sub(b.insts.len()));
                funcs[f].body = new;
                any = true;
                break;
            }
        }
    }
    any
}

/// The function with these loops written out, if their rounds are known and take no more than so many instructions.
pub(crate) fn written_out(
    t: &mut Tables<'_>,
    b: &Body<Mono>,
    loops: &Set<InstId>,
    most: usize,
) -> Option<Body<Mono>> {
    let mut edit = Unroll::new(t, b, loops, most);
    let new = Copier::run(b, &mut edit);
    edit.failed.is_empty().then_some(new)
}

/// Writes out the loops that the source marks. Gives whether there were any, or `None` when one of them has no end that is known.
///
/// Bodies have to be clean, because nobody looks up here what a variable holds.
pub fn unroll(
    m: &mut Module<Mono>,
    order: &[FuncId],
    space: &mut Room,
    diags: &mut Diags,
) -> Option<bool> {
    let (mut t, funcs) = split(m);
    let mut any = false;
    let mut room = space.insts(SIZE);
    let errors = diags.errors();
    for &f in order {
        let b = &funcs[f].body;
        let mut loops = marked_loops(b);
        for &id in idle_loops(&mut t, b).iter() {
            loops.insert(id);
        }
        if loops.is_empty() {
            continue;
        }
        any = true;
        let mut edit = Unroll::new(&mut t, b, &loops, room);
        let new = Copier::run(b, &mut edit);
        for &(id, why) in &edit.failed {
            let d = refusal(&b.insts[id], why);
            match why {
                Why::TooLarge => space.refuse(SIZE, diags, d),
                Why::TooMany | Why::Unknown(_) => diags.push(d),
            }
        }
        room = room.saturating_sub(new.insts.len().saturating_sub(b.insts.len()));
        funcs[f].body = new;
        if space.is_over() {
            return None;
        }
        if room == 0 && diags.errors() > errors {
            // The other loops have no room only because of the one that has been reported.
            break;
        }
    }
    (diags.errors() == errors).then_some(any)
}

/// The loops that the source wants written out.
fn marked_loops(b: &Body<Mono>) -> Set<InstId> {
    let is_marked = |id: &InstId| {
        let i = &b.insts[*id];
        i.op == Op::Loop && i.flags & flags::FORCE_UNROLL != 0
    };
    b.order
        .as_slice()
        .iter()
        .copied()
        .filter(is_marked)
        .collect()
}

/// The loops that are known to end before their first round does anything.
fn idle_loops(t: &mut Tables<'_>, b: &Body<Mono>) -> Set<InstId> {
    let mut found = Set::new();
    for &id in b.order.as_slice() {
        if b.insts[id].op != Op::Loop {
            continue;
        }
        let mut first = First {
            b,
            t,
            known: Map::new(),
        };
        let r = b.insts[id].regions.at(0);
        first.pass(b.regions[r].params, b.args(id));
        let jump = first.jump(r).map(|j| &b.insts[j]);
        if jump.is_some_and(|j| (j.op, j.data) == (Op::Break, id.0)) {
            found.insert(id);
        }
    }
    found
}

/// What the start of a loop does in its first round.
struct First<'a, 'b> {
    b: &'a Body<Mono>,
    t: &'a mut Tables<'b>,
    /// The values that are known there.
    known: Map<ValueId, Val>,
}

impl First<'_, '_> {
    fn look_up(&self, v: Val) -> Val {
        let known = v.as_value().and_then(|v| self.known.get(&v));
        known.copied().unwrap_or(v)
    }
    fn pass(&mut self, to: Range<ValueId>, args: &[Val]) {
        for (v, &a) in to.iter().zip(args) {
            let a = self.look_up(a);
            self.known.insert(v, a);
        }
    }
    /// The jump with which a region ends, if it is known and nothing with an effect comes before it.
    fn jump(&mut self, r: RegionId) -> Option<InstId> {
        let b = self.b;
        for &id in b.insts_of(r) {
            let i = &b.insts[id];
            if i.op.is_terminator() {
                return Some(id);
            }
            let args: List<Val> = b.args(id).iter().map(|&a| self.look_up(a)).collect();
            let region = match i.op {
                Op::Block => 0,
                Op::If => (<Tables as Facts<Mono>>::number(self.t, args[0])? == 0) as usize,
                op if op.has_regions() || !op.is_removable() => return None,
                op => {
                    if i.results.len() == 1 {
                        let v = i.results.at(0);
                        let ty = b.values[v];
                        if let Some(x) = Facts::<Mono>::fold(self.t, op, i.data, &args, ty) {
                            self.known.insert(v, x);
                        }
                    }
                    continue;
                }
            };
            let jump = self.jump(i.regions.at(region))?;
            if (b.insts[jump].op, b.insts[jump].data) != (Op::Break, id.0) {
                return Some(jump);
            }
            self.pass(i.results, b.args(jump));
        }
        None
    }
}

/// Why a loop cannot be written out.
#[derive(Clone, Copy)]
enum Why {
    /// Whether it ends after a round is decided only when the program runs, at this place if there is one.
    Unknown(Option<Loc>),
    TooMany,
    TooLarge,
}

fn refusal(i: &Inst, why: Why) -> Diag {
    let most = i.data.checked_sub(1);
    let what = match (why, most) {
        (Why::Unknown(_), None) => text!(
            "'[ForceUnroll]' writes out all rounds of this loop, but how many there are is known only when the program runs"
        ),
        (Why::TooMany, None) => text!(
            "'[ForceUnroll]' writes out all rounds of this loop, but the loop goes on after {ROUNDS} rounds"
        ),
        (Why::TooLarge, _) => text!(
            "'[ForceUnroll]' writes out all rounds of this loop, and the program gets more than {SIZE} instructions that way"
        ),
        (_, Some(0)) => {
            text!(
                "the number in the '[ForceUnroll]' of this loop is negative, so it allows no round"
            )
        }
        (_, Some(n)) => {
            let goes_on = match why {
                Why::Unknown(_) => "may go on",
                _ => "goes on",
            };
            let rounds = if n == 1 { "round" } else { "rounds" };
            text!("this loop {goes_on} after {n} {rounds}, and its '[ForceUnroll]' allows no more")
        }
    };
    let help = match (why, most) {
        (Why::Unknown(_), None) => {
            "compare with a constant to end the loop, or leave '[ForceUnroll]' out"
        }
        (Why::Unknown(_) | Why::TooMany, Some(_)) => {
            "write in '[ForceUnroll]' how many rounds the loop has at most"
        }
        _ => "let the loop end earlier, or leave '[ForceUnroll]' out",
    };
    let d = Diag::error(40020, Span::at(i.loc, 1), what).help(help);
    match why {
        Why::Unknown(Some(loc)) if loc != i.loc => d.label(
            Span::at(loc, 1),
            "whether the loop goes on is decided here, when the program runs",
        ),
        _ => d,
    }
}

/// What the jumps to a place have given for one of its values.
#[derive(Clone, Copy, PartialEq)]
enum Given {
    Nothing,
    Always(Val),
    Different,
}

/// A block that stands for a place where jumps of the source go.
#[derive(Clone, Copy)]
struct Place {
    block: InstId,
    /// How many values there were before it.
    before: usize,
}

/// A loop that is being written out.
struct Open {
    id: InstId,
    /// How many of the unknown choices are around the loop.
    around: usize,
    /// The choice by which the current round may leave the loop, if there is one that is not known.
    exit: Option<Loc>,
}

struct Unroll<'a, 'b> {
    t: &'a mut Tables<'b>,
    /// The loops to write out.
    loops: &'a Set<InstId>,
    /// For the results of constructs, and for the parameters of the regions of loops that are written out.
    given: Table<ValueId, Given>,
    /// Where `break` goes, for constructs of which only one region is left and for loops that are written out.
    ends: Table<InstId, Option<Place>>,
    /// Where `continue` and `next` go, for loops that are written out.
    parts: Table<InstId, Option<Place>>,
    open: List<Open>,
    /// The places of the choices around the current instruction whose outcome is not known.
    unknown: List<Loc>,
    /// Whether `fallthrough` leads to the next region without a jump, because its `switch` is gone.
    falls: bool,
    /// How many instructions there may be in the end.
    most: usize,
    /// The loops that cannot be written out. The copy is of no use when there are any.
    failed: List<(InstId, Why)>,
}

type C<'a, 'b> = &'a mut Copier<'b, Mono, Mono>;

impl Edit<Mono, Mono> for Unroll<'_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: C<'_, '_>, id: InstId) -> bool {
        if self.is_full(c) {
            // Every loop around this fails now, so the rest of its round does not matter.
            c.out.emit(Op::Unreachable, 0, &[], &[]);
            return true;
        }
        let i = c.src.insts[id];
        match i.op {
            Op::Break | Op::Continue | Op::Next => self.jump(c, id),
            Op::Fallthrough => return self.falls,
            _ if self.loops.contains(&id) => self.write_out(c, id),
            op if op.has_regions() => self.construct(c, id),
            _ if i.results.len() == 1 => {
                let old = i.results.at(0);
                let args = c.vals(c.src.args(id), self);
                let ty = c.src.values[old];
                c.out.flags = i.flags;
                let new = reduce::reduce(self.t, &mut c.out, i.op, i.data, &args, ty);
                c.out.flags = 0;
                if let Some(new) = new {
                    c.map(old, new);
                }
                return new.is_some();
            }
            _ => return false,
        }
        true
    }
}

impl<'a, 'b> Unroll<'a, 'b> {
    fn new(t: &'a mut Tables<'b>, b: &Body<Mono>, loops: &'a Set<InstId>, room: usize) -> Self {
        let mut given = Table::new();
        given.resize(b.values.len(), Given::Nothing);
        let mut ends = Table::new();
        ends.resize(b.insts.len(), None);
        Unroll {
            t,
            loops,
            given,
            parts: ends.clone(),
            ends,
            open: List::new(),
            unknown: List::new(),
            falls: false,
            most: b.insts.len() + room,
            failed: List::new(),
        }
    }
    /// Whether the rounds take too much. What is outside of such loops always has room.
    fn is_full(&self, c: C) -> bool {
        !self.open.is_empty() && c.out.body().insts.len() > self.most
    }
    fn number(&self, v: Val) -> Option<u64> {
        <Tables as Facts<Mono>>::number(self.t, v)
    }

    fn jump(&mut self, c: C, id: InstId) {
        let src = c.src;
        let i = src.insts[id];
        let target = InstId(i.data);
        let t = src.insts[target];
        let (place, to) = match i.op {
            Op::Break => (self.ends[target], t.results),
            Op::Continue => (self.parts[target], src.regions[t.regions.at(1)].params),
            _ => (self.parts[target], src.regions[t.regions.at(0)].params),
        };
        let args = c.vals(src.args(id), self);
        for (v, &a) in to.iter().zip(&args) {
            self.given[v] = match self.given[v] {
                Given::Nothing => Given::Always(a),
                Given::Always(x) if x == a => Given::Always(x),
                _ => Given::Different,
            };
        }
        match place {
            Some(p) => c.out.jump(Op::Break, p.block, &args),
            None => {
                let to = c.target(target);
                c.out.jump(i.op, to, &args);
            }
        }
        if i.op == Op::Break
            && let Some(o) = self.open.iter_mut().find(|o| o.id == target)
            && o.exit.is_none()
        {
            o.exit = self.unknown[o.around..].last().copied();
        }
    }

    /// Opens a block for a place. `to` are the values that jumps give there, as the source calls them.
    fn begin(&mut self, c: C, to: Range<ValueId>) -> Place {
        self.forget(to);
        let before = c.out.body().values.len();
        let types: List<TypeId> = to.iter().map(|v| c.src.values[v]).collect();
        let block = c.out.begin(Op::Block, 0, &[], 1, &types);
        c.out.open(block, 0, &[]);
        Place { block, before }
    }
    fn forget(&mut self, values: Range<ValueId>) {
        for v in values.iter() {
            self.given[v] = Given::Nothing;
        }
    }
    /// Closes the block of a place and gives the values behind it, or `None` when nothing gets there.
    fn end(&mut self, c: C, p: Place, to: Range<ValueId>) -> Option<List<Val>> {
        let body = c.out.body();
        let jump = c.out.last().filter(|j| {
            let j = &body.insts[*j];
            j.op == Op::Break && j.data == p.block.0
        });
        let values = jump.map(|j| List::from(body.args(j)));
        if c.out.exits(p.block) == values.is_some() as u32 {
            // Without the block, all that is known about its values stays known.
            c.out.dissolve();
            return values;
        }
        c.out.close();
        Some(self.behind(c, p, to))
    }
    /// The values behind a construct. One that all jumps give is known there, too, unless it was made inside.
    fn behind(&self, c: C, p: Place, to: Range<ValueId>) -> List<Val> {
        let is_seen = |x: &Val| x.as_value().is_none_or(|x| x.index() < p.before);
        let values = to.iter().enumerate().map(|(k, v)| match self.given[v] {
            Given::Always(x) if is_seen(&x) => x,
            _ => c.out.result(p.block, k),
        });
        values.collect()
    }

    /// Copies a construct. When it is known which of its regions runs, only that one is left of it.
    fn construct(&mut self, c: C, id: InstId) {
        let src = c.src;
        let i = src.insts[id];
        let falls = self.falls;
        let values = match self.chosen(c, id) {
            Some(first) => {
                let p = self.begin(c, i.results);
                self.ends[id] = Some(p);
                self.falls = true;
                for r in i.regions.iter().skip(first) {
                    c.region_insts(r, self);
                    if c.out.ended() {
                        break;
                    }
                }
                self.ends[id] = None;
                self.end(c, p, i.results)
            }
            None => {
                self.forget(i.results);
                let before = c.out.body().values.len();
                let choices = self.unknown.len();
                if let Some(&v) = src.args(id).first()
                    && i.op != Op::Loop
                {
                    let made = c.out.def(c.val(v, self));
                    let loc = made.map_or(i.loc, |d| c.out.body().insts[d].loc);
                    self.unknown.push(loc);
                }
                self.falls = false;
                c.copy(id, self);
                self.unknown.truncate(choices);
                let block = c.target(id);
                Some(self.behind(c, Place { block, before }, i.results))
            }
        };
        self.falls = falls;
        for (v, x) in i.results.iter().zip(values.into_iter().flatten()) {
            c.map(v, x);
        }
    }
    /// The region that runs, if that is known.
    fn chosen(&mut self, c: C, id: InstId) -> Option<usize> {
        let src = c.src;
        let op = src.insts[id].op;
        if op == Op::Block {
            return Some(0);
        }
        if op == Op::Loop {
            return None;
        }
        let v = c.val(src.args(id)[0], self);
        let n = self.number(v)?;
        if op == Op::If {
            return Some((n == 0) as usize);
        }
        let cases = src.cases_of(id);
        for (k, case) in cases.iter().enumerate() {
            for &v in src.args.slice(case.values) {
                let v = c.val(v, self);
                if self.number(v)? == n {
                    return Some(k);
                }
            }
        }
        cases.iter().position(|c| c.default)
    }

    /// Copies the rounds of a loop one after the other, until one does not go on.
    fn write_out(&mut self, c: C, id: InstId) {
        let src = c.src;
        let i = src.insts[id];
        let others = self.failed.len();
        let has_no_room = c.out.body().insts.len() > self.most;
        let mut values = c.vals(src.args(id), self);
        let p = self.begin(c, i.results);
        // One failure is enough to know about, and after it the size may be exceeded without a loop around.
        if others > 0 && has_no_room || self.failed.iter().any(|f| f.0 == id) {
            return self.leave_open(c, p, i.results);
        }
        self.ends[id] = Some(p);
        self.open.push(Open {
            id,
            around: self.unknown.len(),
            exit: None,
        });
        let most = match i.data {
            0 => ROUNDS + 1,
            n => n,
        };
        let mut begun = 0;
        // Set when the last round may have left the loop, with the place that decides it.
        let mut exit = None;
        let why = loop {
            if begun == most {
                break Some(exit.map_or(Why::TooMany, Why::Unknown));
            }
            begun += 1;
            let exits = c.out.exits(p.block);
            if let Some(o) = self.open.last_mut() {
                o.exit = None;
            }
            let next = self.part(c, id, 0, &values);
            let next = next.and_then(|v| self.part(c, id, 1, &v));
            let is_full = self.is_full(c);
            if c.out.exits(p.block) > exits {
                exit = Some(self.open.last().and_then(|o| o.exit));
            } else if !is_full {
                exit = None;
            }
            if is_full {
                break Some(exit.map_or(Why::TooLarge, Why::Unknown));
            }
            let Some(next) = next else { break None };
            values = next;
        };
        self.open.pop();
        self.ends[id] = None;
        let Some(why) = why else {
            let values = self.end(c, p, i.results);
            for (v, x) in i.results.iter().zip(values.into_iter().flatten()) {
                c.map(v, x);
            }
            return;
        };
        // A loop inside may well end once the number of this round is known, so only the outer one is reported.
        // The size is another matter: then the one inside without an end is the reason.
        let inside = &self.failed[others..];
        let is_reason = |f: &(InstId, Why)| matches!(f.1, Why::Unknown(_));
        if !matches!(why, Why::TooLarge) || !inside.iter().any(is_reason) {
            self.failed.truncate(others);
            self.failed.push((id, why));
        }
        self.leave_open(c, p, i.results);
    }
    /// Closes the block of a loop that has failed. What comes after it is still looked at, with results that nobody knows.
    fn leave_open(&mut self, c: C, p: Place, to: Range<ValueId>) {
        c.out.close();
        for (k, v) in to.iter().enumerate() {
            let x = c.out.result(p.block, k);
            c.map(v, x);
        }
    }
    /// Copies region `k` of a loop for one round. Gives what it hands to the other region, or `None` when the loop does not go on.
    fn part(&mut self, c: C, id: InstId, k: usize, values: &[Val]) -> Option<List<Val>> {
        let src = c.src;
        let regions = src.insts[id].regions;
        let own = src.regions[regions.at(k)].params;
        for (v, &x) in own.iter().zip(values) {
            c.map(v, x);
        }
        let to = src.regions[regions.at(1 - k)].params;
        let p = self.begin(c, to);
        self.parts[id] = Some(p);
        c.region_insts(regions.at(k), self);
        self.parts[id] = None;
        self.end(c, p, to)
    }
}
