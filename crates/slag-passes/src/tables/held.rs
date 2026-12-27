//! Follows constants through variables.
//!
//! **What only ever holds constants is the number of the one that it holds.**
//! `k = A; if (c) k = B;` fills the memory of the thread twice, and every invocation pays for it.
//! Here `A` and `B` become the elements of one table, and `k` becomes the number of an element.
//! It is the same when `k` gets its constants part by part.
//! A row that the program takes out of a table by an index is such a constant as well, and so is a list that comes out of a choice.
//!
//! Variables without lists do not come here, because other passes have made values of them.

mod filled;

use super::{Change, Extent, Home, MOST, extent, homes, is_array, table};
use crate::facts::{Facts, Tables, split};
use crate::pointers::target;
use crate::reduce;
use filled::Left;
use slag_base::{List, Map, Name, Names, Range, Set, Table};
use slag_ir::*;

/// The most constants among which a variable chooses.
const MOST_CHOICES: usize = 1 << 16;

/// The most numbers in all tables of a program that repeat the rows of another one beside other constants.
/// To copy a row costs less than to have a large table many times.
const MOST_REPEATED: u64 = 1 << 14;

/// Which part of a list or struct a step leads to.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Part {
    /// A field, or an element whose number is known.
    Known(u32),
    /// An element whose number only the running shader knows, in an array of this length.
    Each(u32),
}

#[derive(Clone, Copy)]
struct Step {
    part: Part,
    /// The number of the element. A field has none.
    index: Val,
}

/// What a variable or value gets: a constant, or what another one holds, or a part of these.
struct Source {
    from: Val,
    way: List<Step>,
}

/// All sources that differ only in what the running shader knows.
type Family = (Val, List<Part>);

/// Variables and values that get what others of them hold, so that all choose among the same constants.
struct Group {
    /// The constants, one after the other.
    choices: List<ConstId>,
    /// The number of the first constant of each family.
    families: Map<Family, u32>,
    /// The only constant, or the list of all.
    whole: ConstId,
    /// Whether the program looks for something in the list. Otherwise only the numbers count, because parts of these constants go to another group.
    is_searched: bool,
    /// The table that has them all in this order already, and the way to them. The number of the constant is that of the only element whose number is not known.
    there: Option<Family>,
}

/// What the variables of a function hold, and its values with lists.
struct Held {
    homes: Table<ValueId, Option<Home>>,
    defs: Table<ValueId, Option<InstId>>,
    /// What is in a variable behind each store, where that is known although the store is about a part of it.
    left: Map<InstId, Left>,
    /// Only those that never get anything but constants are here.
    sources: Map<ValueId, List<Source>>,
    /// One of the group, which stands for all.
    leaders: Map<ValueId, ValueId>,
    /// All of the group that each of these stands for.
    members: Map<ValueId, List<ValueId>>,
    /// The groups in which a variable or a choice is, and those that these get parts of.
    groups: Map<ValueId, Group>,
}

/// Replaces variables that only ever hold constants by the number of the constant, and gives the functions that have changed.
///
/// What a program reads before it has stored something is undefined, so any of the constants is right there.
pub fn follow_constants(m: &mut Module<Mono>, names: &mut Names) -> List<FuncId> {
    let mut tables: Map<ConstId, Val> = Map::new();
    let known: List<(ConstId, GlobalId)> = (m.globals.iter())
        .filter(|(_, g)| g.kind == GlobalKind::Const)
        .filter_map(|(id, g)| Some((g.init?, id)))
        .collect();
    for (k, g) in known {
        let at = m.global_addr(g);
        tables.get_or_insert_with(k, || at);
    }
    let mut finder = Finder {
        old: tables.keys().copied().collect(),
        is_known: tables.keys().copied().collect(),
        room: MOST,
        repeated: MOST_REPEATED,
        extents: Map::new(),
        kinds: Map::new(),
    };
    let mut found: List<(FuncId, Held)> = List::new();
    let (mut t, funcs) = split(m);
    for (f, func) in funcs.iter() {
        found.extend(finder.held(&mut t, &func.body).map(|held| (f, held)));
    }
    for (f, held) in &found {
        for (leader, group) in held.groups.iter() {
            if !group.is_searched || group.there.is_some() || tables.contains_key(&group.whole) {
                continue;
            }
            let b = &m.funcs[*f].body;
            let var = held.defs[*leader].map(|d| b.insts[d]);
            let name = match var.filter(|i| i.op == Op::Var).map(|i| Name(i.data)) {
                Some(name) if name != Name::NONE => name,
                _ => names.add("table"),
            };
            let (mut t, _) = split(m);
            let ty = Facts::<Mono>::const_ty(&mut t, Val::constant(group.whole));
            let g = m.globals.push(table(name, ty, group.whole));
            let at = m.global_addr(g);
            tables.insert(group.whole, at);
        }
    }
    let (mut t, funcs) = split(m);
    for (f, held) in &found {
        let mut edit = Follower {
            t: &mut t,
            held,
            tables: &tables,
            cells: Map::new(),
            numbers: Map::new(),
            places: Map::new(),
            shown: Map::new(),
            joins: Set::new(),
        };
        funcs[*f].body = Copier::run(&funcs[*f].body, &mut edit);
    }
    found.iter().map(|(f, _)| *f).collect()
}

/// Whether the values of a type are only numbers, and whether there are lists of them.
#[derive(Clone, Copy)]
struct Kind {
    is_plain: bool,
    has_list: bool,
}

struct Finder {
    /// The constants that have a table from the start.
    old: Set<ConstId>,
    /// These, and all for which there is room.
    is_known: Set<ConstId>,
    /// How many numbers new tables may still have, because the output names each of them.
    /// A constant that can be chosen counts too, so that no program makes this pass slow.
    room: u64,
    /// The same for tables that repeat rows of others.
    repeated: u64,
    extents: Map<TypeId, Extent>,
    kinds: Map<TypeId, Kind>,
}

impl Finder {
    fn kind(&mut self, t: &Tables, ty: TypeId) -> Kind {
        *self.kinds.get_or_insert_with(ty, || {
            let is_other = |t: Type| {
                !matches!(
                    t,
                    Type::Scalar(_)
                        | Type::Vector(..)
                        | Type::Matrix { .. }
                        | Type::CoopVec { .. }
                        | Type::Array { .. }
                        | Type::LateArray { .. }
                        | Type::Struct(_)
                )
            };
            Kind {
                is_plain: !contains(t.types, t.structs, ty, is_other),
                has_list: contains(t.types, t.structs, ty, is_array),
            }
        })
    }
    /// Whether a value would be a variable in the output if the program chooses it.
    fn is_list(&mut self, t: &Tables, ty: TypeId) -> bool {
        let kind = self.kind(t, ty);
        kind.is_plain && kind.has_list
    }

    fn held(&mut self, t: &mut Tables, b: &Body<Mono>) -> Option<Held> {
        let has_any = b.insts.as_slice().iter().any(|i| i.op == Op::Var)
            || b.values.iter().any(|(_, &ty)| self.is_list(t, ty));
        if !has_any {
            return None;
        }
        let mut stored: List<(ValueId, InstId, Change)> = List::new();
        let homes = homes(t, b, |home, id, change| {
            if let Home::Local(v) = home {
                stored.push((v, id, change));
            }
        });
        let mut held = Held {
            homes,
            defs: b.definitions(),
            left: Map::new(),
            sources: Map::new(),
            leaders: Map::new(),
            members: Map::new(),
            groups: Map::new(),
        };
        let those = |is: fn(Change) -> bool| -> Set<ValueId> {
            let all = stored.iter().filter(|(_, _, change)| is(*change));
            all.map(|(v, ..)| *v).collect()
        };
        let any = those(|change| matches!(change, Change::Any));
        let parts = those(|change| matches!(change, Change::Part));
        let parts = parts.iter().copied().filter(|v| !any.contains(v)).collect();
        held.left = filled::contents(t, b, &held, self, &parts);
        let mut unknown: List<ValueId> = List::new();
        // Those for which there has to be a table, because no other place holds the same.
        let mut searched: List<ValueId> = List::new();
        let mut get = |held: &mut Held, v: ValueId, from: Option<Source>| match from {
            Some(s) => held.sources.get_or_insert_with(v, List::new).push(s),
            None => unknown.push(v),
        };
        for (v, id, change) in stored {
            let ty = Facts::<Mono>::pointee(t, b.values[v]);
            let x = match (held.left.get(&id), change) {
                (Some(Left::Unseen), _) => continue,
                (Some(Left::Whole(k)), _) => Some(Val::constant(*k)),
                (None, Change::Whole(x)) => Some(x),
                (None, Change::Part | Change::Any) => None,
            };
            let x = x.filter(|_| self.kind(t, ty).is_plain);
            get(&mut held, v, x.and_then(|x| Source::whole(t, x)));
            searched.push(v);
        }
        for v in b.params().iter() {
            get(&mut held, v, None);
        }
        for id in b.walk() {
            let i = &b.insts[id];
            let args = b.args(id);
            if let Some(to) = target(b, id) {
                for (v, &x) in to.iter().zip(args) {
                    if self.is_list(t, b.values[v]) {
                        get(&mut held, v, Source::whole(t, x));
                        searched.push(v);
                    }
                }
                continue;
            }
            // The results of these come from the jumps out of them.
            if i.op.has_regions() {
                continue;
            }
            for v in i.results.iter() {
                if !self.is_list(t, b.values[v]) {
                    continue;
                }
                let from = match i.op {
                    Op::Load => held.part_at(t, b, args[0]),
                    Op::Elem | Op::Field => {
                        if args[0].is_const() {
                            searched.push(v);
                        }
                        held.part_of(t, b, id)
                    }
                    Op::Select => {
                        searched.push(v);
                        get(&mut held, v, Source::whole(t, args[1]));
                        Source::whole(t, args[2])
                    }
                    _ => None,
                };
                get(&mut held, v, from);
            }
        }
        loop {
            held.forget(core::mem::take(&mut unknown));
            held.gather();
            for v in &searched {
                if let Some(&leader) = held.leaders.get(v)
                    && self.make_table(t, &mut held, leader).is_none()
                {
                    unknown.push(leader);
                }
            }
            if unknown.is_empty() {
                break;
            }
        }
        (!held.sources.is_empty()).then_some(held)
    }

    /// Finds the constants of a group in which the program looks for something. Gives `None` if there cannot be a table of them.
    fn make_table(&mut self, t: &mut Tables, held: &mut Held, leader: ValueId) -> Option<()> {
        self.resolve(t, held, leader)?;
        let group = held.groups.get_mut(&leader)?;
        group.is_searched = true;
        if group.choices.len() == 1 || self.is_known.contains(&group.whole) {
            return Some(());
        }
        let mut families = group.families.keys();
        if let (Some(all), None) = (families.next(), families.next())
            && all.0.as_const().is_some_and(|k| self.old.contains(&k))
            && all.1.iter().filter(|p| matches!(p, Part::Each(_))).count() == 1
        {
            group.there = Some(all.clone());
            return Some(());
        }
        let ty = Facts::<Mono>::const_ty(t, Val::constant(group.whole));
        // Only the host knows the size of such a table, so nobody could write it down.
        if contains(t.types, t.structs, ty, |t| {
            matches!(t, Type::LateArray { .. })
        }) {
            return None;
        }
        let families = group.families.len();
        let repeats = families > 1 && group.choices.len() > families;
        let numbers = extent(t, ty, &mut self.extents).parts;
        if repeats {
            self.repeated = self.repeated.checked_sub(numbers)?;
        }
        self.room = self.room.checked_sub(numbers)?;
        self.is_known.insert(group.whole);
        Some(())
    }
    /// Finds the constants of a group and of all that it gets parts of. Gives `None` if there are too many or none.
    fn resolve(&mut self, t: &mut Tables, held: &mut Held, leader: ValueId) -> Option<()> {
        if held.groups.contains_key(&leader) {
            return Some(());
        }
        let most = self.room.min(MOST_CHOICES as u64) as usize;
        let mut choices: List<ConstId> = List::new();
        let mut families: Map<Family, u32> = Map::new();
        for &v in &held.members[&leader].clone() {
            for n in 0..held.sources[&v].len() {
                let s = &held.sources[&v][n];
                let Some(family) = held.family(t, s) else {
                    continue;
                };
                if families.contains_key(&family) {
                    continue;
                }
                families.insert(family.clone(), choices.len() as u32);
                match family.0.as_value() {
                    // A part has a smaller type than what it is a part of, so this ends.
                    Some(from) => {
                        self.resolve(t, held, from)?;
                        for &k in &held.groups[&from].choices {
                            expand(t, k, &family.1, most, &mut choices)?;
                        }
                    }
                    None => expand(t, family.0.as_const()?, &family.1, most, &mut choices)?,
                }
            }
        }
        self.room = self.room.checked_sub(choices.len() as u64)?;
        let first = *choices.first()?;
        let whole = match choices.iter().all(|k| *k == first) {
            true => {
                choices.truncate(1);
                first
            }
            false => {
                let ty = Facts::<Mono>::const_ty(t, Val::constant(first));
                let all = t.types.array(ty, choices.len() as u32);
                t.consts.add(Const::Composite(all, choices.clone()))
            }
        };
        let group = Group {
            choices,
            families,
            whole,
            is_searched: false,
            there: None,
        };
        held.groups.insert(leader, group);
        Some(())
    }
}

/// Appends the constants that a way leads to, for every number that a step can have.
fn expand(
    t: &mut Tables,
    k: ConstId,
    way: &[Part],
    most: usize,
    out: &mut List<ConstId>,
) -> Option<()> {
    let Some((&part, rest)) = way.split_first() else {
        out.push(k);
        return (out.len() <= most).then_some(());
    };
    match part {
        Part::Known(n) => {
            let k = fold::part(t, k, n)?;
            expand(t, k, rest, most, out)
        }
        Part::Each(len) => (0..len).try_for_each(|n| {
            let k = fold::part(t, k, n)?;
            expand(t, k, rest, most, out)
        }),
    }
}

impl Source {
    /// The source of something that gets a value as it is.
    fn whole(t: &Tables, from: Val) -> Option<Source> {
        let is_known = |k: ConstId| {
            matches!(
                t.consts.get(k),
                Const::Composite(..) | Const::Zero(_) | Const::Undef(_)
            )
        };
        let way = List::new();
        from.as_const()
            .is_none_or(is_known)
            .then_some(Source { from, way })
    }
    /// The same with the known steps from a constant already made.
    fn part(t: &mut Tables, mut from: Val, way: List<Step>) -> Option<Source> {
        let mut known = 0;
        if let Some(mut k) = from.as_const() {
            while let Some(Step {
                part: Part::Known(n),
                ..
            }) = way.get(known)
            {
                k = fold::part(t, k, *n)?;
                known += 1;
            }
            from = Val::constant(k);
        }
        let way = way[known..].iter().copied().collect();
        Some(Source { from, way })
    }
}

impl Held {
    /// The variable that an address leads into.
    fn local(&self, at: Val) -> Option<ValueId> {
        match self.homes[at.as_value()?] {
            Some(Home::Local(v)) => Some(v),
            _ => None,
        }
    }
    /// The numbers of the parts that lead from a variable to a place in it, if the source decides them all.
    fn known_way(
        t: &mut Tables,
        b: &Body<Mono>,
        defs: &Table<ValueId, Option<InstId>>,
        mut at: Val,
    ) -> Option<List<u32>> {
        let mut way = List::new();
        loop {
            let id = defs[at.as_value()?]?;
            if b.insts[id].op == Op::Var {
                way.reverse();
                return Some(way);
            }
            let Part::Known(n) = Self::step(t, b, id)?.part else {
                return None;
            };
            way.push(n);
            at = b.args(id)[0];
        }
    }
    /// The step to an element, a row, a component or a field.
    fn step(t: &mut Tables, b: &Body<Mono>, id: InstId) -> Option<Step> {
        let args = b.args(id);
        let field = |n| Step {
            part: Part::Known(n),
            index: args[0],
        };
        let of = args[0];
        let ty = match of.as_value() {
            Some(v) => b.values[v],
            None => Facts::<Mono>::const_ty(t, of),
        };
        let ty = match b.insts[id].op {
            Op::Field | Op::FieldPtr => return Some(field(b.insts[id].data)),
            Op::ElemPtr => Facts::<Mono>::pointee(t, ty),
            _ => ty,
        };
        let len = match t.types.get(ty) {
            Type::Array { len, .. } | Type::CoopVec { len, .. } => len,
            Type::Vector(_, n) => n as u32,
            Type::Matrix { rows, .. } => rows as u32,
            _ => return None,
        };
        let index = args[1];
        let part = match Facts::<Mono>::number(t, index) {
            Some(n) => Part::Known(u32::try_from(n).ok().filter(|n| *n < len)?),
            // Every other index would lead outside.
            None if len == 1 => Part::Known(0),
            None => Part::Each(len),
        };
        Some(Step { part, index })
    }
    /// What lies at an address, if that is in a variable or a table.
    fn part_at(&self, t: &mut Tables, b: &Body<Mono>, mut at: Val) -> Option<Source> {
        let mut way = List::new();
        let from = loop {
            let Some(v) = at.as_value() else {
                break Facts::<Mono>::stored(t, at)?;
            };
            let id = self.defs[v]?;
            match b.insts[id].op {
                Op::Var => break at,
                Op::FieldPtr | Op::ElemPtr => way.push(Self::step(t, b, id)?),
                _ => return None,
            }
            at = b.args(id)[0];
        };
        way.reverse();
        Source::whole(t, from)?;
        Source::part(t, from, way)
    }
    /// What an instruction takes out of a value.
    fn part_of(&self, t: &mut Tables, b: &Body<Mono>, id: InstId) -> Option<Source> {
        let from = b.args(id)[0];
        let step = Self::step(t, b, id)?;
        Source::whole(t, from)?;
        Source::part(t, from, List::from([step]))
    }

    /// Lets go of what gets something unknown, and of all that gets this from there.
    fn forget(&mut self, unknown: List<ValueId>) {
        let mut users: Map<ValueId, List<ValueId>> = Map::new();
        for (&v, sources) in self.sources.iter() {
            for from in sources.iter().filter_map(|s| s.from.as_value()) {
                users.get_or_insert_with(from, List::new).push(v);
            }
        }
        // A variable in which nothing is ever stored has no source.
        let never = users.keys().filter(|v| !self.sources.contains_key(v));
        let mut open: List<ValueId> = never.copied().collect();
        open.extend(unknown);
        let mut gone: Set<ValueId> = Set::new();
        while let Some(v) = open.pop() {
            if gone.insert(v)
                && let Some(users) = users.get(&v)
            {
                open.extend(users.iter().copied());
            }
        }
        let mut old = core::mem::take(&mut self.sources);
        let kept = old.iter_mut().filter(|(v, _)| !gone.contains(v));
        self.sources = kept.map(|(&v, s)| (v, core::mem::take(s))).collect();
    }
    /// Finds the groups.
    fn gather(&mut self) {
        let mut open: Map<ValueId, List<ValueId>> = Map::new();
        for (&v, sources) in self.sources.iter() {
            open.get_or_insert_with(v, List::new);
            let same = sources.iter().filter(|s| s.way.is_empty());
            for from in same.filter_map(|s| s.from.as_value()) {
                open.get_or_insert_with(v, List::new).push(from);
                open.get_or_insert_with(from, List::new).push(v);
            }
        }
        self.leaders = Map::new();
        self.members = Map::new();
        self.groups = Map::new();
        for &v in self.sources.keys() {
            let mut next = List::from([v]);
            while let Some(u) = next.pop() {
                if !self.leaders.contains_key(&u) {
                    self.leaders.insert(u, v);
                    next.extend(open[&u].iter().copied());
                }
            }
            // In the order of the source, so that the first constant of the user is the first of the table.
            let members = self.members.get_or_insert_with(self.leaders[&v], List::new);
            members.push(v);
        }
    }
    /// The family of a source. What has no value or comes from the same group has none.
    fn family(&self, t: &Tables, s: &Source) -> Option<Family> {
        let from = match s.from.as_value() {
            Some(_) if s.way.is_empty() => return None,
            Some(v) => Val::value(self.leaders[&v]),
            None if Facts::<Mono>::is_undef(t, s.from) => return None,
            None => s.from,
        };
        Some((from, s.way.iter().map(|s| s.part).collect()))
    }
    fn group(&self, v: ValueId) -> Option<&Group> {
        self.groups.get(self.leaders.get(&v)?)
    }
    /// The variable that an address leads into if it is the number of a constant.
    fn variable_at(&self, at: Val) -> Option<ValueId> {
        let v = self.local(at)?;
        self.group(v).map(|_| v)
    }
}

struct Follower<'a, 'b> {
    t: &'a mut Tables<'b>,
    held: &'a Held,
    /// The address of the table for each constant.
    tables: &'a Map<ConstId, Val>,
    /// The variable with the number, for each variable that chooses among several constants.
    cells: Map<ValueId, Val>,
    /// The number of the constant that a value is.
    numbers: Map<ValueId, Val>,
    /// Where in a table a value lies.
    places: Map<ValueId, Val>,
    /// What stands for the variables that a debugger shows.
    shown: Map<ValueId, Val>,
    /// The constructs that pass on numbers.
    joins: Set<InstId>,
}

type C<'x, 'y> = &'x mut Copier<'y, Mono, Mono>;

impl<'a> Follower<'a, '_> {
    fn uint(&mut self, n: u32) -> Val {
        Facts::<Mono>::uint(self.t, n)
    }
    fn emit(&mut self, c: C, op: Op, args: &[Val], ty: TypeId) -> Val {
        reduce::val(self.t, &mut c.out, op, 0, args, ty)
    }
    /// The address of the constant with this number.
    fn choice(&mut self, c: C, group: &Group, n: Val) -> Val {
        if let Some((all, way)) = &group.there {
            let mut ty = Facts::<Mono>::const_ty(self.t, *all);
            let mut at = self.tables[&all.as_const().expect("a table is a constant")];
            for part in way {
                let (op, data, index) = match (self.t.types.get(ty), *part) {
                    (Type::Struct(s), Part::Known(k)) => {
                        ty = self.t.structs[s].fields[k as usize].ty;
                        (Op::FieldPtr, k, None)
                    }
                    (Type::Array { elem, .. }, part) => {
                        ty = elem;
                        let index = match part {
                            Part::Known(k) => self.uint(k),
                            Part::Each(_) => n,
                        };
                        (Op::ElemPtr, 0, Some(index))
                    }
                    (t, _) => unreachable!("{t:?} has no parts that a way leads to"),
                };
                let to = self.t.types.ptr(ty, Space::Private);
                let args: List<Val> = [at].into_iter().chain(index).collect();
                at = c.out.val(op, data, &args, to);
            }
            return at;
        }
        let at = self.tables[&group.whole];
        if group.choices.len() == 1 {
            return at;
        }
        let ty = Facts::<Mono>::const_ty(self.t, Val::constant(group.choices[0]));
        let ty = self.t.types.ptr(ty, Space::Private);
        c.out.val(Op::ElemPtr, 0, &[at, n], ty)
    }
    /// The address of a field or element.
    fn step(&mut self, c: C, at: Val, id: InstId) -> Val {
        let i = c.src.insts[id];
        let ty = c.src.values[i.results.first().expect("a part is a result")];
        let to = match i.op {
            Op::Field | Op::Elem => ty,
            _ => Facts::<Mono>::pointee(self.t, ty),
        };
        let to = self.t.types.ptr(to, Space::Private);
        match i.op {
            Op::Field | Op::FieldPtr => c.out.val(Op::FieldPtr, i.data, &[at], to),
            _ => {
                let index = c.val(c.src.args(id)[1], self);
                c.out.val(Op::ElemPtr, 0, &[at, index], to)
            }
        }
    }
    /// The number of a constant or value in the group that it is passed on to.
    fn number_of(&mut self, group: &Group, x: Val) -> Val {
        if group.choices.len() == 1 {
            return self.uint(0);
        }
        match x.as_value() {
            Some(v) => self.numbers[&v],
            None => match group.families.get(&(x, List::new())) {
                Some(&n) => self.uint(n),
                None => self.uint(0),
            },
        }
    }
    /// The number of a source in the group that it is passed on to. `first` is the number of what it is a part of.
    fn number_from(&mut self, c: C, group: &Group, s: &Source, first: Val) -> Val {
        let Some(family) = self.held.family(self.t, s) else {
            return first;
        };
        if group.choices.len() == 1 {
            return self.uint(0);
        }
        let uint = Facts::<Mono>::uint_ty(self.t);
        let mut n = first;
        for s in &s.way {
            if let Part::Each(len) = s.part {
                let (len, k) = (self.uint(len), c.val(s.index, self));
                let k = self.emit(c, Op::Cast, &[k], uint);
                n = self.emit(c, Op::Mul, &[n, len], uint);
                n = self.emit(c, Op::Add, &[n, k], uint);
            }
        }
        let before = self.uint(group.families[&family]);
        self.emit(c, Op::Add, &[n, before], uint)
    }
    /// Notes that a value lies at this address of a table.
    fn put(&mut self, c: C, v: ValueId, at: Val) {
        let whole = c.out.val(Op::Load, 0, &[at], c.src.values[v]);
        c.map(v, whole);
        self.places.insert(v, at);
    }
    /// Notes that a value is the constant with this number.
    fn set(&mut self, c: C, v: ValueId, group: &Group, n: Val) {
        let at = self.choice(c, group, n);
        self.put(c, v, at);
        self.numbers.insert(v, n);
    }
    /// Notes that a value is a part of another one or of a constant, which lies at this address.
    fn found(&mut self, c: C, v: ValueId, at: Val, s: &Source, first: Val) {
        self.put(c, v, at);
        let held = self.held;
        if let Some(group) = held.group(v) {
            let n = self.number_from(c, group, s, first);
            self.numbers.insert(v, n);
        }
    }

    /// Whether the number of a constant is passed on to this parameter or result.
    fn is_number(&self, v: ValueId) -> bool {
        self.held.group(v).is_some()
    }
    fn types(&mut self, b: &Body<Mono>, vs: Range<ValueId>) -> List<TypeId> {
        let uint = Facts::<Mono>::uint_ty(self.t);
        let ty = |v| match self.is_number(v) {
            true => uint,
            false => b.values[v],
        };
        vs.iter().map(ty).collect()
    }
    fn arguments(&mut self, c: C, vs: &[Val], to: Range<ValueId>) -> List<Val> {
        let held = self.held;
        let each = vs.iter().zip(to.iter());
        each.map(|(&x, to)| match held.group(to) {
            Some(group) => self.number_of(group, x),
            None => c.val(x, self),
        })
        .collect()
    }
    fn receive(&mut self, c: C, old: Range<ValueId>, new: Range<ValueId>) {
        // What nothing leads to needs no values.
        if c.out.ended() {
            return;
        }
        let held = self.held;
        for (v, new) in old.iter().zip(new.iter().map(Val::value)) {
            let Some(group) = held.group(v) else {
                c.map(v, new);
                continue;
            };
            self.set(c, v, group, new);
        }
    }
    /// Finds the constants of the parameters of a loop once more, for the region between two rounds.
    /// It sees the parameters, but nothing that the round has made from them.
    fn see_again(&mut self, c: C, params: Range<ValueId>) {
        let held = self.held;
        for v in params.iter() {
            if let Some(group) = held.group(v) {
                self.set(c, v, group, self.numbers[&v]);
            }
        }
    }
    /// Copies a construct some of whose parameters or results are numbers now.
    fn construct(&mut self, c: C, id: InstId) {
        let src = c.src;
        let i = src.insts[id];
        self.joins.insert(id);
        let results = self.types(src, i.results);
        let new = match i.op {
            Op::Loop => {
                let to = src.regions[i.regions.at(0)].params;
                let args = self.arguments(c, src.args(id), to);
                c.out
                    .begin(Op::Loop, i.data, &args, i.regions.len(), &results)
            }
            Op::Switch => {
                let cases = src.cases_of(id).iter();
                let cases: List<(&[Val], bool)> = cases
                    .map(|c| (src.args.slice(c.values), c.default))
                    .collect();
                let on = c.val(src.args(id)[0], self);
                c.out.begin_switch(on, &cases, &results)
            }
            op => {
                let args = c.vals(src.args(id), self);
                c.out.begin(op, i.data, &args, i.regions.len(), &results)
            }
        };
        c.out.set_flags(new, i.flags);
        c.map_target(id, new);
        for (k, r) in i.regions.iter().enumerate() {
            let params = src.regions[r].params;
            let tys = self.types(src, params);
            let opened = c.out.open(new, k, &tys);
            self.receive(c, params, opened);
            if i.op == Op::Loop && k == 1 {
                self.see_again(c, src.regions[i.regions.at(0)].params);
            }
            c.region_insts(r, self);
            c.out.close();
        }
        c.out.end_unless_left(new);
        let made = c.out.results(new);
        self.receive(c, i.results, made);
    }

    /// Makes the number for a variable, and what a debugger sees in its place.
    fn declare(&mut self, c: C, v: ValueId, group: &Group, id: InstId) {
        let i = c.src.insts[id];
        if group.choices.len() == 1 {
            c.map(v, self.tables[&group.whole]);
        } else {
            let uint = Facts::<Mono>::uint_ty(self.t);
            let to = Facts::<Mono>::local(self.t, uint);
            let cell = c.out.val(Op::Var, i.data, &[], to);
            // Whatever is read before something is stored has to be in the table.
            let first = self.uint(0);
            c.out.emit(Op::Store, 0, &[cell, first], &[]);
            c.map(v, cell);
            self.cells.insert(v, cell);
        }
        if i.flags & flags::SHOWN != 0 {
            let ty = Facts::<Mono>::pointee(self.t, c.src.values[v]);
            let shown = c.out.val(Op::Shown, i.data, &[], ty);
            self.shown.insert(v, shown);
        }
    }
    /// Tells a debugger about a store as the source has it, also where nobody looks at what it leaves.
    fn tell(&mut self, c: C, shown: Val, id: InstId) {
        let i = c.src.insts[id];
        let args = c.src.args(id);
        let way = Held::known_way(self.t, c.src, &self.held.defs, args[0]);
        let way = way.expect("only stores with a known place are followed");
        let mut told: List<Val> = List::from([shown, c.val(args[1], self)]);
        told.extend(way.iter().map(|&n| self.uint(n)));
        let mask = Swizzle(i.data);
        if i.op == Op::Store {
            c.out.emit(Op::Tell, 0, &told, &[]);
            return;
        }
        let ty = Facts::<Mono>::ty_of(self.t, &c.out, told[1]);
        let scalar = self.t.types.get(ty).scalar().expect("a vector has numbers");
        let scalar = self.t.types.scalar(scalar);
        for (k, component) in mask.iter().enumerate() {
            let (from, k) = (told[1], self.uint(k as u32));
            let mut told = told.clone();
            if mask.len() > 1 {
                told[1] = self.emit(c, Op::Elem, &[from, k], scalar);
            }
            told.push(self.uint(component));
            c.out.emit(Op::Tell, 0, &told, &[]);
        }
    }
    /// Reads something that is in a variable or a table. Gives `false` if other passes have to do that.
    fn load(&mut self, c: C, id: InstId) -> bool {
        let src = c.src;
        let v = src.insts[id].results.first().expect("a load has a result");
        let at = src.args(id)[0];
        let var = self.held.variable_at(at);
        if var.is_none() && !self.held.sources.contains_key(&v) {
            return false;
        }
        let zero = self.uint(0);
        let Some(var) = var else {
            let s = self.held.part_at(self.t, src, at);
            let s = s.expect("what is followed has a source");
            let at = c.val(at, self);
            self.found(c, v, at, &s, zero);
            return true;
        };
        let held = self.held;
        let group = held
            .group(var)
            .expect("only those with constants are found");
        let n = match self.cells.get(&var) {
            Some(&cell) => {
                let uint = Facts::<Mono>::uint_ty(self.t);
                c.out.val(Op::Load, 0, &[cell], uint)
            }
            None => zero,
        };
        // The steps from the variable to the part, the last one first.
        let mut steps: List<InstId> = List::new();
        let mut from = at;
        while let Some(d) = from.as_value().and_then(|v| held.defs[v])
            && src.insts[d].op != Op::Var
        {
            steps.push(d);
            from = src.args(d)[0];
        }
        let mut to = self.choice(c, group, n);
        for &d in steps.iter().rev() {
            to = self.step(c, to, d);
        }
        match held.sources.contains_key(&v) {
            true => {
                let s = held.part_at(self.t, src, at);
                let s = s.expect("what is followed has a source");
                self.found(c, v, to, &s, n);
            }
            false => self.put(c, v, to),
        }
        true
    }
}

impl Edit<Mono, Mono> for Follower<'_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, k: ConstId) -> Val {
        Val::constant(k)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let src = c.src;
        let held = self.held;
        let i = src.insts[id];
        let args = src.args(id);
        if i.op.has_regions() {
            let mut own = i.results.iter();
            let mut any = own.any(|v| self.is_number(v));
            for r in i.regions.iter() {
                let mut params = src.regions[r].params.iter();
                any |= params.any(|v| self.is_number(v));
            }
            if any {
                self.construct(c, id);
            }
            return any;
        }
        if let Some(to) = target(src, id)
            && self.joins.contains(&InstId(i.data))
        {
            let args = self.arguments(c, args, to);
            let target = c.target(InstId(i.data));
            c.out.jump(i.op, target, &args);
            return true;
        }
        match i.op {
            Op::Var => {
                let v = i.results.at(0);
                let Some(group) = held.group(v) else {
                    return false;
                };
                self.declare(c, v, group, id);
            }
            Op::Store | Op::StoreSwizzle => {
                let Some(v) = held.variable_at(args[0]) else {
                    return false;
                };
                let group = held.group(v).expect("only those with constants are found");
                let x = match held.left.get(&id) {
                    Some(Left::Whole(k)) => Some(Val::constant(*k)),
                    Some(Left::Unseen) => None,
                    None => Some(args[1]),
                };
                if let (Some(&cell), Some(x)) = (self.cells.get(&v), x) {
                    let n = self.number_of(group, x);
                    c.out.emit(Op::Store, 0, &[cell, n], &[]);
                }
                if let Some(&shown) = self.shown.get(&v) {
                    self.tell(c, shown, id);
                }
            }
            // It names a parameter of a function that got the address, and a debugger only follows addresses of variables.
            Op::Tell if held.variable_at(args[1]).is_some() => {}
            // Whatever reads the part goes there itself.
            Op::FieldPtr | Op::ElemPtr if held.variable_at(args[0]).is_some() => {
                let v = i.results.at(0);
                let none = Facts::<Mono>::undef(self.t, src.values[v]);
                c.map(v, none);
            }
            Op::Load => return self.load(c, id),
            Op::Field | Op::Elem => {
                let v = i.results.at(0);
                let place = args[0]
                    .as_value()
                    .and_then(|x| self.places.get(&x).copied());
                let s = match held.sources.contains_key(&v) {
                    true => held.part_of(self.t, src, id),
                    false => None,
                };
                let zero = self.uint(0);
                match (place, s) {
                    (Some(at), Some(s)) => {
                        let first = args[0].as_value().and_then(|x| self.numbers.get(&x));
                        let first = first.copied().unwrap_or(zero);
                        let at = self.step(c, at, id);
                        self.found(c, v, at, &s, first);
                    }
                    (Some(at), None) => {
                        let at = self.step(c, at, id);
                        self.put(c, v, at);
                    }
                    // The constant has no address, but the table with its rows has one.
                    (None, Some(s)) => {
                        let Some(group) = held.group(v) else {
                            return false;
                        };
                        let n = self.number_from(c, group, &s, zero);
                        self.set(c, v, group, n);
                    }
                    (None, None) => return false,
                }
            }
            Op::Select => {
                let v = i.results.at(0);
                let Some(group) = held.group(v) else {
                    return false;
                };
                let uint = Facts::<Mono>::uint_ty(self.t);
                let on = c.val(args[0], self);
                let (a, b) = (
                    self.number_of(group, args[1]),
                    self.number_of(group, args[2]),
                );
                let n = self.emit(c, Op::Select, &[on, a, b], uint);
                self.set(c, v, group, n);
            }
            _ => return false,
        }
        true
    }
}
