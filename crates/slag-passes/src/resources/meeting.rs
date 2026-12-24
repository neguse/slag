//! What is known before the program runs about the values at a point where ways join.
//!
//! Each way brings its own resources.
//! Where they differ, the point has a [`Group`]: a number tells the ways apart, and says for several values at once which resource they are.
//! So the texture and the sampler that one `if` chooses together are two pairs and not four.
//! Resources that different decisions have chosen before get groups of their own, because all combinations of them can occur.
//!
//! The analysis asks again until nothing changes, and what a point knows only ever grows.
//! That is why it ends: values are taken apart at most down to their resources, groups are only divided, and each combination is added once.

use super::*;
use slag_base::id;

id!(ChoiceId);

/// The combinations that one number may stand for without a question whether its resources belong together.
///
/// A loop that changes the order of its textures in different ways can reach every order, and their number grows without measure.
const JOINT: usize = 64;
/// The possibilities of one number. Each needs code of its own, so more of them are of no use to anybody.
pub(super) const WAYS: usize = 1 << 10;

/// The first of the values that are made where the ways join, and which part of it when its parts are decided one by one.
pub(super) type Point = (ValueId, u32);

/// All points of a function.
#[derive(Default)]
pub(super) struct Meetings {
    all: Map<Point, Meeting>,
    /// How many choices the function has.
    choices: u32,
    /// Whether a choice has more possibilities than [`WAYS`]. What it decides about is unknown then.
    pub is_full: bool,
}

impl Meetings {
    /// The parameters of the function have brought these choices along.
    pub fn after(from: &[Origin]) -> Self {
        Meetings {
            all: Map::new(),
            choices: choices_in(from).len() as u32,
            is_full: false,
        }
    }
    /// Notes what the values are on one way. Gives what is known about them now, and whether that is new.
    ///
    /// `differs` says that threads can come here on different ways.
    pub fn arrive(
        &mut self,
        t: T,
        at: Point,
        tys: &[TypeId],
        from: &[Origin],
        differs: bool,
    ) -> (List<Origin>, bool) {
        if !self.all.contains_key(&at) {
            let new = Meeting::new(t, tys, differs, &mut self.choices);
            self.all.insert(at, new);
        }
        let m = self.all.get_mut(&at).expect("it is there now");
        let changed = m.arrive(t, tys, from, &mut self.choices);
        self.is_full |= m.groups.iter().any(Group::is_full);
        (m.origins(), changed)
    }
    pub fn origins(&self, at: Point) -> List<Origin> {
        self.all.get(&at).map_or_else(List::new, |m| m.origins())
    }
    /// For a choice that is made at a point, the way that values with these origins come on.
    /// When an earlier choice decides about that, there is one way for each of its possibilities. A way on which nothing has been set is `None`.
    pub fn ways(
        &mut self,
        t: T,
        at: Point,
        tys: &[TypeId],
        from: &[Origin],
        made: ChoiceId,
    ) -> (Option<ChoiceId>, List<Option<usize>>) {
        let m = self.all.get_mut(&at).expect("the analysis was here");
        let (found, _) = m.arrivals(t, tys, from);
        let g = m.groups.iter().position(|g| g.id == made);
        let g = g.expect("the choice is made here");
        let own = found.iter().filter(|a| a.group == g);
        let own: List<&Arrival> = own.collect();
        let by = own.iter().find_map(|a| choice_of(&a.origin));
        let ways = (0..by.map_or(1, |(_, n)| n)).map(|k| {
            let way = way_of(&own, k, m.groups[g].width);
            let is_set = way.iter().any(|o| *o != Origin::Nothing);
            let mut all = m.groups[g].ways.iter();
            all.position(|w| w.iter().zip(&way).all(|(a, b)| covers(a, b)))
                .filter(|_| is_set)
        });
        (by.map(|(id, _)| id), ways.collect())
    }
}

/// How a value is taken apart.
enum Shape {
    Data,
    Several,
    /// A column in the ways of a group.
    Leaf {
        group: usize,
        column: usize,
    },
    Parts(List<Shape>),
}

/// Values that one number decides about.
struct Group {
    id: ChoiceId,
    width: usize,
    /// What the value of each column is on each way. A way that says nothing about a value does not disagree with any other.
    ways: List<List<Origin>>,
}

struct Meeting {
    shapes: List<Shape>,
    groups: List<Group>,
    differs: bool,
}

/// What one way says about one column.
struct Arrival {
    group: usize,
    column: usize,
    origin: Origin,
}

/// The choice that decides which resource this is, and how many possibilities it has.
fn choice_of(o: &Origin) -> Option<(ChoiceId, usize)> {
    match o {
        Origin::Choice(id, of) => Some((*id, of.len())),
        _ => None,
    }
}

/// What the arrivals say on possibility `k` of the choice that decides about them.
fn way_of(own: &[&Arrival], k: usize, width: usize) -> List<Origin> {
    let mut way = List::from_iter((0..width).map(|_| Origin::Nothing));
    for a in own {
        way[a.column] = match &a.origin {
            Origin::Choice(_, of) => of[k].clone(),
            o => o.clone(),
        };
    }
    way
}

/// Whether both are the same resource. Whether threads agree about an index is another matter.
fn same(a: &Origin, b: &Origin) -> bool {
    match (a, b) {
        (Origin::Place(g, a), Origin::Place(h, b)) => {
            let same = |(a, b): (&Step<bool>, &Step<bool>)| match (a, b) {
                (Step::Index(_), Step::Index(_)) => true,
                (a, b) => a == b,
            };
            g == h && a.len() == b.len() && a.iter().zip(b).all(same)
        }
        (a, b) => a == b,
    }
}

/// Whether the first says everything that the second does.
fn covers(a: &Origin, b: &Origin) -> bool {
    *b == Origin::Nothing || same(a, b)
}

/// Adds what the second says to the first. Gives whether that was new.
fn fill(a: &mut Origin, b: &Origin) -> bool {
    let before = a.clone();
    match (&mut *a, b) {
        (_, Origin::Nothing) => {}
        (Origin::Place(_, a), Origin::Place(_, b)) => {
            for (a, b) in a.iter_mut().zip(b) {
                if let (Step::Index(a), Step::Index(b)) = (a, b) {
                    *a |= *b;
                }
            }
        }
        (a, b) => *a = b.clone(),
    }
    *a != before
}

impl Group {
    fn new(next: &mut u32, width: usize) -> Self {
        *next += 1;
        Group {
            id: ChoiceId(*next - 1),
            width,
            ways: List::new(),
        }
    }
    fn is_full(&self) -> bool {
        self.ways.len() > WAYS
    }
    fn insert(&mut self, way: List<Origin>) -> bool {
        if self.is_full() || way.iter().all(|o| *o == Origin::Nothing) {
            return false;
        }
        let agrees = |w: &&mut List<Origin>| {
            let mut both = w.iter().zip(&way);
            both.all(|(a, b)| *a == Origin::Nothing || covers(a, b))
        };
        if let Some(old) = self.ways.iter_mut().find(agrees) {
            let both = old.iter_mut().zip(&way);
            return both.fold(false, |new, (a, b)| fill(a, b) || new);
        }
        self.ways.push(way);
        true
    }
    /// A column that gets a group of its own, because this one has more ways than resources that belong together explain.
    ///
    /// Independent decisions multiply, so there are many more ways than resources in any column.
    fn surplus(&self) -> Option<usize> {
        if self.ways.len() <= JOINT {
            return None;
        }
        let is_known = |k: &usize| self.ways.iter().any(|w| w[*k] != Origin::Nothing);
        let second = (0..self.width).filter(is_known).nth(1)?;
        let different = |k: usize| {
            let all: Set<&Origin> = self.ways.iter().map(|w| &w[k]).collect();
            all.len()
        };
        let most = (0..self.width).map(different).max()?;
        (self.ways.len() > 2 * most).then_some(second)
    }
}

impl Meeting {
    fn new(t: T, tys: &[TypeId], differs: bool, next: &mut u32) -> Self {
        let mut m = Meeting {
            shapes: List::new(),
            groups: List::from([Group::new(next, 0)]),
            differs,
        };
        for &ty in tys {
            let shape = match leads(t, ty) {
                true => m.leaf(0),
                false => Shape::Data,
            };
            m.shapes.push(shape);
        }
        m
    }
    fn arrive(&mut self, t: T, tys: &[TypeId], from: &[Origin], next: &mut u32) -> bool {
        let (found, mut changed) = self.arrivals(t, tys, from);
        for g in 0..self.groups.len() {
            changed |= self.add(g, &found, next);
        }
        changed
    }
    /// What values with these origins say about the columns. Values are taken apart here as far as that is necessary.
    fn arrivals(&mut self, t: T, tys: &[TypeId], from: &[Origin]) -> (List<Arrival>, bool) {
        let mut found = List::new();
        let mut changed = false;
        let mut shapes = core::mem::take(&mut self.shapes);
        for ((shape, &ty), from) in shapes.iter_mut().zip(tys).zip(from) {
            changed |= self.visit(t, shape, ty, from, &mut found);
        }
        self.shapes = shapes;
        (found, changed)
    }
    fn visit(
        &mut self,
        t: T,
        shape: &mut Shape,
        ty: TypeId,
        from: &Origin,
        found: &mut List<Arrival>,
    ) -> bool {
        let mut changed = false;
        let tys = parts_of(t, ty);
        if let Shape::Leaf { group, column } = *shape {
            let has_to_part = self.has_to_part(t, group, column, ty, from);
            if *from == Origin::Several || has_to_part && tys.is_empty() {
                *shape = Shape::Several;
                return true;
            }
            if !has_to_part {
                found.push(Arrival {
                    group,
                    column,
                    origin: from.clone(),
                });
                return false;
            }
            *shape = self.take_apart(t, group, column, ty, &tys);
            changed = true;
        }
        let Shape::Parts(kids) = shape else {
            return changed;
        };
        let Origin::Parts(parts) = spread(t, from, ty) else {
            unreachable!("a value that has parts can be taken apart");
        };
        for ((kid, ty), from) in kids.iter_mut().zip(tys).zip(&parts) {
            changed |= self.visit(t, kid, ty, from, found);
        }
        changed
    }
    /// A new column.
    fn leaf(&mut self, group: usize) -> Shape {
        let g = &mut self.groups[group];
        g.width += 1;
        for w in &mut g.ways {
            w.push(Origin::Nothing);
        }
        Shape::Leaf {
            group,
            column: g.width - 1,
        }
    }
    /// Gives each part of a value a column in the place of that of the value.
    fn take_apart(
        &mut self,
        t: T,
        group: usize,
        column: usize,
        ty: TypeId,
        tys: &[TypeId],
    ) -> Shape {
        let first = self.groups[group].width;
        let mut kids = List::new();
        for &ty in tys {
            kids.push(match holds(t, ty) {
                true => self.leaf(group),
                false => Shape::Data,
            });
        }
        for w in &mut self.groups[group].ways {
            let whole = core::mem::replace(&mut w[column], Origin::Nothing);
            if let Origin::Parts(parts) = spread(t, &whole, ty) {
                let own = parts.into_iter().zip(tys);
                let own = own.filter(|(_, ty)| holds(t, **ty)).map(|(p, _)| p);
                for (to, p) in w[first..].iter_mut().zip(own) {
                    *to = p;
                }
            }
        }
        Shape::Parts(kids)
    }
    /// Whether a value has to be taken apart: when its parts come from different places already,
    /// and when there is data in it, which is a value of its own if the places differ.
    fn has_to_part(&self, t: T, group: usize, column: usize, ty: TypeId, from: &Origin) -> bool {
        if matches!(from, Origin::Parts(_)) {
            return true;
        }
        if matches!(t.types.get(ty), Type::Ptr { .. }) || data_beside(t, ty) == 0 {
            return false;
        }
        let new: &[Origin] = match from {
            Origin::Choice(_, of) => of,
            o => core::slice::from_ref(o),
        };
        let old = self.groups[group].ways.iter().map(|w| &w[column]);
        let mut known = old.chain(new).filter(|o| **o != Origin::Nothing);
        let first = known.next();
        first.is_some_and(|first| known.any(|o| !same(first, o)))
    }
    fn add(&mut self, g: usize, found: &[Arrival], next: &mut u32) -> bool {
        let own: List<&Arrival> = found.iter().filter(|a| a.group == g).collect();
        let mut ids: List<ChoiceId> = List::new();
        for (id, _) in own.iter().filter_map(|a| choice_of(&a.origin)) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        let is_by = |a: &Arrival, id| choice_of(&a.origin).is_some_and(|(by, _)| by == id);
        let mut groups = List::from([g]);
        for &id in ids.iter().skip(1) {
            let columns = own.iter().filter(|a| is_by(a, id)).map(|a| a.column);
            let columns: List<usize> = columns.collect();
            groups.push(self.divide(g, &columns, next));
        }
        let mut changed = groups.len() > 1;
        for (k, &g) in groups.iter().enumerate() {
            // What no choice decides stays with the first group.
            let is_mine = |a: &&&Arrival| match choice_of(&a.origin) {
                None => k == 0,
                Some((id, _)) => ids[k] == id,
            };
            let mine: List<&Arrival> = own.iter().filter(is_mine).copied().collect();
            let ways = mine.iter().find_map(|a| choice_of(&a.origin));
            for way in 0..ways.map_or(1, |(_, n)| n) {
                let way = way_of(&mine, way, self.groups[g].width);
                changed |= self.groups[g].insert(way);
            }
            while let Some(column) = self.groups[g].surplus() {
                self.divide(g, &[column], next);
                changed = true;
            }
        }
        changed
    }
    /// Moves columns into a group of their own. They keep their numbers there.
    fn divide(&mut self, g: usize, columns: &[usize], next: &mut u32) -> usize {
        let new = self.groups.len();
        let mut other = Group::new(next, self.groups[g].width);
        for mut way in core::mem::take(&mut self.groups[g].ways) {
            let mut moved = List::from_iter(way.iter().map(|_| Origin::Nothing));
            for &k in columns {
                core::mem::swap(&mut way[k], &mut moved[k]);
            }
            self.groups[g].insert(way);
            other.insert(moved);
        }
        self.groups.push(other);
        let mut open: List<&mut Shape> = self.shapes.iter_mut().collect();
        while let Some(shape) = open.pop() {
            match shape {
                Shape::Parts(kids) => open.extend(kids.iter_mut()),
                Shape::Leaf { group, column } if *group == g && columns.contains(column) => {
                    *group = new;
                }
                _ => {}
            }
        }
        new
    }
    fn origins(&self) -> List<Origin> {
        self.shapes.iter().map(|s| self.origin(s)).collect()
    }
    fn origin(&self, shape: &Shape) -> Origin {
        let (group, column) = match shape {
            Shape::Data => return Origin::Data,
            Shape::Several => return Origin::Several,
            Shape::Parts(kids) => {
                return Origin::Parts(kids.iter().map(|k| self.origin(k)).collect());
            }
            Shape::Leaf { group, .. } if self.groups[*group].is_full() => return Origin::Several,
            Shape::Leaf { group, column } => (&self.groups[*group], *column),
        };
        let mut all: List<Origin> = group.ways.iter().map(|w| w[column].clone()).collect();
        if self.differs {
            for o in &mut all {
                if let Origin::Place(_, steps) = o {
                    for s in steps.iter_mut() {
                        if let Step::Index(differs) = s {
                            *differs = true;
                        }
                    }
                }
            }
        }
        let mut one = Origin::Nothing;
        let is_one = all.iter().all(|o| {
            let agrees = one == Origin::Nothing || covers(&one, o);
            if agrees {
                fill(&mut one, o);
            }
            agrees
        });
        match is_one {
            true => one,
            // Only passing it on is possible with what code of the target has made.
            false if all.iter().any(asm::is_made) => Origin::Several,
            false => Origin::Choice(group.id, all),
        }
    }
}
