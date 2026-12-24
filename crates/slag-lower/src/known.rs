//! Finds shifts and divisions whose numbers have no result that all targets agree on.
//!
//! The numbers are often not next to the operator, but in a variable or behind a condition.
//! So this follows the values through a function, along the ways that can run, until nothing new comes out.
//! A value counts as known only when it is the same however the program gets there.
//! What a variable has in the first round of a loop is therefore no reason for a message.

use crate::flow::{BlockId, Flow, Way, in_order};
use slag_base::{Id, List, Map, Set, Table};
use slag_ir::*;
use slag_sema::World;
use slag_sema::disputed::{Disputed, can_be_wrong};

/// Following variables costs time for each block and each variable. Beyond this product, a function gets no messages.
const MOST_STATES: usize = 1 << 18;
/// Every round follows the values through one more loop inside the others.
const MOST_ROUNDS: usize = 16;

/// What the search has to know about types and constants, which each form of the program keeps in its own way.
pub trait Numbers<P: Phase> {
    /// The kind of number, if the values of a type are single numbers.
    fn kind(&mut self, ty: P::Ty) -> Option<Scalar>;
    /// The same for what is at an address.
    fn kind_at(&mut self, address: P::Ty) -> Option<Scalar>;
    fn number(&mut self, c: P::Const) -> Option<(Scalar, u64)>;
}

/// What is known about a value.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fact {
    /// No way that has been followed so far leads to it.
    Open,
    Is(Scalar, u64),
    /// Nobody can say, or it has several values.
    Any,
}

impl Fact {
    fn or(self, other: Fact) -> Fact {
        match (self, other) {
            (Fact::Open, f) | (f, Fact::Open) => f,
            (a, b) if a == b => a,
            _ => Fact::Any,
        }
    }
    fn number(self) -> Option<u64> {
        match self {
            Fact::Is(_, n) => Some(n),
            _ => None,
        }
    }
}

/// Finds them all, in the order of the source as far as the program has kept it.
pub fn disputed<P: Phase>(body: &Body<P>, numbers: &mut impl Numbers<P>) -> List<Disputed> {
    let mut found = List::new();
    // Most functions have none that is worth a second look.
    let is_suspect = |numbers: &mut dyn Numbers<P>, id: InstId| {
        let op = body.insts[id].op;
        if !matches!(op, Op::Shl | Op::Shr | Op::Div | Op::Rem) {
            return false;
        }
        let kind = body.result(id).and_then(|v| numbers.kind(body.values[v]));
        let Some(kind) = kind.filter(|k| k.is_int()) else {
            return false;
        };
        let right = body.args(id)[1].as_const();
        // A constant without a number depends on generic arguments, and has its turn once they are known.
        let is_wrong = |c| {
            let n = numbers.number(c);
            n.is_some_and(|(_, n)| can_be_wrong(op, kind, n))
        };
        right.is_none_or(is_wrong)
    };
    if !body
        .order
        .as_slice()
        .iter()
        .any(|&id| is_suspect(numbers, id))
    {
        return found;
    }
    let mut s = Search {
        body,
        numbers,
        variables: Map::new(),
        facts: Table::new(),
        ends: Table::new(),
        changed: false,
    };
    let walk = body.walk();
    s.find_variables(&walk);
    let possible = s.possible(&walk);
    let suspects: List<InstId> = walk
        .iter()
        .copied()
        .filter(|&id| is_suspect(s.numbers, id))
        .filter(|&id| {
            body.args(id)[1]
                .as_value()
                .is_none_or(|v| possible.contains(&v))
        })
        .collect();
    if suspects.is_empty() {
        return found;
    }
    let flow = Flow::new(body, |_, _| None);
    if !s.follow(&flow) {
        return found;
    }
    for id in suspects {
        if s.ends[flow.block_of(id)].is_none() {
            continue;
        }
        let i = &body.insts[id];
        let (left, right) = (s.fact(body.args(id)[0]), s.fact(body.args(id)[1]));
        let kind = body.result(id).and_then(|v| s.numbers.kind(body.values[v]));
        let (Some(kind), Fact::Is(of, n)) = (kind, right) else {
            continue;
        };
        let left = left.number();
        let is_zero = matches!(i.op, Op::Div | Op::Rem) && n == 0;
        if is_zero || fold::depends_on_target(i.op, kind, left, n) {
            found.push(Disputed {
                op: i.op,
                kind,
                left,
                right: (of, n),
                at: i.loc,
            });
        }
    }
    found
}

struct Search<'a, P: Phase, N> {
    body: &'a Body<P>,
    numbers: &'a mut N,
    /// The variables that are only read and set as a whole, with their places in a [`State`].
    variables: Map<ValueId, usize>,
    facts: Table<ValueId, Fact>,
    /// What the variables have at the end of each block. `None` when no way leads there.
    ends: Table<BlockId, Option<State>>,
    changed: bool,
}

type State = List<Fact>;

impl<P: Phase, N: Numbers<P>> Search<'_, P, N> {
    fn find_variables(&mut self, walk: &[InstId]) {
        let body = self.body;
        let mut lent = Set::new();
        for &id in walk {
            let is_whole = matches!(body.insts[id].op, Op::Load | Op::Store);
            for v in body.args(id).iter().skip(is_whole as usize) {
                if let Some(v) = v.as_value() {
                    lent.insert(v);
                }
            }
        }
        for &id in walk {
            if body.insts[id].op == Op::Var
                && let Some(v) = body.result(id).filter(|v| !lent.contains(v))
                && self.numbers.kind_at(body.values[v]).is_some()
            {
                self.variables.insert(v, self.variables.len());
            }
        }
    }
    fn variable(&self, address: Val) -> Option<usize> {
        self.variables.get(&address.as_value()?).copied()
    }
    /// The values that can turn out to be known. This is quick, and rules out most divisions by a size that the host sets.
    fn possible(&mut self, walk: &[InstId]) -> Set<ValueId> {
        let mut found = Set::new();
        let mut set = Set::new();
        for _ in 0..MOST_ROUNDS {
            let before = (found.len(), set.len());
            for &id in walk {
                let i = &self.body.insts[id];
                let args = self.body.args(id);
                let is_possible = |v: Val| v.as_value().is_none_or(|v| found.contains(&v));
                let variable = args.first().and_then(|&v| self.variable(v));
                let gives = match (i.op, variable) {
                    (Op::Store, Some(x)) => {
                        if is_possible(args[1]) {
                            set.insert(x);
                        }
                        false
                    }
                    (Op::Load, Some(x)) => set.contains(&x),
                    // What a jump brings along is not worth a closer look here.
                    (op, _) if op.has_regions() => {
                        for r in i.regions.iter() {
                            for v in self.body.regions[r].params.iter() {
                                found.insert(v);
                            }
                        }
                        true
                    }
                    (Op::Select, _) => true,
                    (op, _) => computes(op) && args.iter().all(|&v| is_possible(v)),
                };
                for v in i.results.iter().filter(|_| gives) {
                    found.insert(v);
                }
            }
            if before == (found.len(), set.len()) {
                break;
            }
        }
        found
    }
    /// Follows all values. Says whether that has come to an end.
    fn follow(&mut self, flow: &Flow) -> bool {
        let blocks = flow.blocks.len();
        if self.variables.len().saturating_mul(blocks) > MOST_STATES {
            return false;
        }
        self.facts.resize(self.body.values.len(), Fact::Open);
        self.ends.resize(blocks, None);
        for v in self.body.params().iter() {
            self.facts[v] = Fact::Any;
        }
        let order = in_order(flow);
        for _ in 0..MOST_ROUNDS {
            self.changed = false;
            for &b in &order {
                let Some(mut state) = self.start(flow, b) else {
                    continue;
                };
                for o in flow.blocks[b].iter() {
                    self.step(self.body.order[o], &mut state);
                }
                if self.ends[b].as_ref() != Some(&state) {
                    self.ends[b] = Some(state);
                    self.changed = true;
                }
            }
            if !self.changed {
                return true;
            }
        }
        false
    }
    /// What the variables have where a block starts.
    fn start(&mut self, flow: &Flow, b: BlockId) -> Option<State> {
        if b.index() == 0 {
            return Some((0..self.variables.len()).map(|_| Fact::Open).collect());
        }
        let mut state: Option<State> = None;
        for w in flow.ways_to(b) {
            if self.ends[w.from].is_none() || !self.takes(flow, w) {
                continue;
            }
            match (&mut state, &self.ends[w.from]) {
                (Some(s), Some(from)) => s.iter_mut().zip(from).for_each(|(a, b)| *a = a.or(*b)),
                (_, from) => state.clone_from(from),
            }
        }
        state
    }
    /// Whether a way can be taken, for all that is known about the condition.
    fn takes(&mut self, flow: &Flow, w: &Way) -> bool {
        let body = self.body;
        let i = &body.insts[w.by];
        if !matches!(i.op, Op::If | Op::Switch) {
            return true;
        }
        let n = match self.fact(body.args(w.by)[0]) {
            Fact::Open => return false,
            Fact::Any => return true,
            Fact::Is(_, n) => n,
        };
        let side = match i.op {
            Op::If => Some((n == 0) as usize),
            _ => {
                let cases = body.cases_of(w.by);
                let is_for = |c: &Case| {
                    let mut values = body.args.slice(c.values).iter();
                    values.any(|&v| self.fact(v).number() == Some(n))
                };
                let named = cases.iter().position(is_for);
                named.or_else(|| cases.iter().position(|c| c.default))
            }
        };
        side.is_none_or(|k| flow.entry(w.by, k) == Some(w.to))
    }
    fn step(&mut self, id: InstId, state: &mut State) {
        let body = self.body;
        let i = &body.insts[id];
        let args = body.args(id);
        let variable = args.first().and_then(|&v| self.variable(v));
        let region = |k: usize| {
            let owner = &body.insts[InstId(i.data)];
            body.regions[owner.regions.at(k)].params
        };
        match (i.op, variable) {
            (Op::Store, Some(x)) => state[x] = self.fact(args[1]),
            (Op::Load, Some(x)) => self.learn(i.results, &[state[x]]),
            (Op::Loop, _) => self.pass(body.regions[i.regions.at(0)].params, args),
            (Op::Next, _) => self.pass(region(0), args),
            (Op::Continue, _) => self.pass(region(1), args),
            (Op::Break, _) => self.pass(body.insts[InstId(i.data)].results, args),
            (op, _) if op.has_regions() || op.is_terminator() => {}
            _ => {
                let fact = self.compute(id);
                self.learn(i.results, &[fact]);
                let own = body.result(id).map(Val::value);
                if let Some(x) = own.and_then(|v| self.variable(v)) {
                    // Each round of a loop has a new one, in which nothing is yet.
                    state[x] = Fact::Any;
                }
            }
        }
    }
    fn pass(&mut self, to: Range, args: &[Val]) {
        let facts: List<Fact> = args.iter().map(|&v| self.fact(v)).collect();
        self.learn(to, &facts);
    }
    fn learn(&mut self, to: Range, facts: &[Fact]) {
        for (k, v) in to.iter().enumerate() {
            let old = self.facts[v];
            let new = old.or(facts.get(k).copied().unwrap_or(Fact::Any));
            self.changed |= new != old;
            self.facts[v] = new;
        }
    }
    fn fact(&mut self, v: Val) -> Fact {
        match v.operand::<P::Const>() {
            Operand::Value(v) => self.facts[v],
            Operand::Const(c) => match self.numbers.number(c) {
                Some((kind, n)) => Fact::Is(kind, n),
                None => Fact::Any,
            },
        }
    }
    fn compute(&mut self, id: InstId) -> Fact {
        let body = self.body;
        let (op, args) = (body.insts[id].op, body.args(id));
        let to = body.result(id).filter(|_| computes(op));
        let Some(to) = to.and_then(|v| self.numbers.kind(body.values[v])) else {
            return Fact::Any;
        };
        let facts: List<Fact> = args.iter().map(|&v| self.fact(v)).collect();
        if op == Op::Select {
            return match facts[0] {
                Fact::Open => Fact::Open,
                Fact::Is(_, c) => facts[if c != 0 { 1 } else { 2 }],
                Fact::Any => facts[1].or(facts[2]),
            };
        }
        let mut kind = None;
        let mut known = List::new();
        for f in &facts {
            match *f {
                Fact::Any => return Fact::Any,
                Fact::Open => {}
                Fact::Is(k, n) => {
                    kind = kind.or(Some(k));
                    known.push(n);
                }
            }
        }
        if known.len() < facts.len() {
            return Fact::Open;
        }
        let Some(kind) = kind else { return Fact::Any };
        // A shift by too much has a value in this compiler, but what follows from it says nothing about the program.
        if let &[left, right] = &known[..]
            && fold::depends_on_target(op, kind, Some(left), right)
        {
            return Fact::Any;
        }
        match fold::scalar(op, kind, to, &known) {
            Some(n) => Fact::Is(to, n),
            None => Fact::Any,
        }
    }
}

type Range = slag_base::Range<ValueId>;

/// Whether the result follows from the operands alone.
fn computes(op: Op) -> bool {
    op.effect() == Effect::Pure
}

impl Numbers<Generic> for World {
    fn kind(&mut self, ty: TermId) -> Option<Scalar> {
        if let Some(e) = self.is_enum(ty) {
            // The declarations have been checked before any body, so this is an answer that is already there.
            return self.tag_type(e).ok()?.as_scalar();
        }
        ty.as_scalar()
    }
    fn kind_at(&mut self, address: TermId) -> Option<Scalar> {
        match self.terms.get(address) {
            Term::Mode { ty, .. } => self.kind(ty),
            _ => self.kind(address),
        }
    }
    fn number(&mut self, c: TermId) -> Option<(Scalar, u64)> {
        match self.terms.get(c) {
            Term::Value { ty, bits } => Some((self.kind(ty)?, bits)),
            _ => None,
        }
    }
}

/// Reports what is wrong in a function whatever its generic arguments are.
pub(crate) fn check(w: &mut World, body: &Body<Generic>) {
    for u in disputed(body, w) {
        w.report_disputed(u);
    }
}
