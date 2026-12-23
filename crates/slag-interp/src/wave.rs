//! Operations over the threads of a wave or of a square of four, and `printf`.
//!
//! They always go through the threads in the order of their numbers, whatever order the threads run in. Sums of floats depend on it.

use crate::compute::each;
use crate::machine::{Code, Strand, World};
use crate::printf::{self, Arg};
use crate::scalar;
use crate::{Event, Fault};
use slag_base::{List, Name, Text};
use slag_ir::*;

/// The most threads that a wave can have, because a mask of them has 128 bits.
pub const MAX_WAVE: u32 = 128;

/// The value that changes nothing when it is combined with another one.
fn neutral(op: Wave, s: Scalar) -> u64 {
    let ones = s.wrap(u64::MAX);
    let lowest = s.wrap(1 << (s.bits() - 1));
    match op {
        Wave::PrefixProduct => scalar::cast(Scalar::U32, s, 1),
        Wave::PrefixMin | Wave::PrefixMax if s.is_float() => {
            scalar::format(s).inf(op == Wave::PrefixMax)
        }
        Wave::PrefixMin if s.is_signed() => s.wrap(!lowest),
        Wave::PrefixMin | Wave::PrefixAnd => ones,
        Wave::PrefixMax if s.is_signed() => lowest,
        _ => 0,
    }
}

/// The instruction that combines two values, and whether each thread gets only the result of those before it.
fn combination(op: Wave) -> Option<(Op, bool)> {
    Some(match op {
        Wave::Sum => (Op::Add, false),
        Wave::Product => (Op::Mul, false),
        Wave::Min => (Op::Min, false),
        Wave::Max => (Op::Max, false),
        Wave::And => (Op::BitAnd, false),
        Wave::Or => (Op::BitOr, false),
        Wave::Xor => (Op::BitXor, false),
        Wave::PrefixSum => (Op::Add, true),
        Wave::PrefixProduct => (Op::Mul, true),
        Wave::PrefixMin => (Op::Min, true),
        Wave::PrefixMax => (Op::Max, true),
        Wave::PrefixAnd => (Op::BitAnd, true),
        Wave::PrefixOr => (Op::BitOr, true),
        Wave::PrefixXor => (Op::BitXor, true),
        _ => return None,
    })
}

impl Strand {
    /// The active threads in the order of their numbers.
    fn in_order(&self) -> List<usize> {
        let active = &self.lanes[self.active.start..self.active.end];
        let mut all: List<usize> = active.iter().map(|&t| t as usize).collect();
        if all.first() > all.last() {
            all.reverse();
        }
        all
    }

    pub fn wave<P: Expanded>(
        &mut self,
        w: &mut World<P>,
        c: Code<P>,
        id: InstId,
    ) -> Result<(), Fault> {
        let i = &c.body.insts[id];
        let args = c.body.args(id);
        let op = Wave::from_bits(i.data);
        let Some(result) = i.results.first() else {
            return Ok(());
        };
        let out = self.value_slot(c, result);
        let ty = c.program.module.types.get(c.body.values[result]);
        let slots = c.program.own.types[c.body.values[result]].slots as usize;
        let to = ty.scalar().unwrap_or(Scalar::U32);
        let (a, n, s) = match args.first() {
            Some(&v) => {
                let ty = c.program.type_of(c.body, v);
                (
                    self.slot(c, v),
                    c.program.slots_of(c.body, v),
                    ty.scalar().unwrap_or(Scalar::U32),
                )
            }
            None => (0, 0, Scalar::U32),
        };
        let b = args.get(1).map_or(0, |&v| self.slot(c, v));
        let size = w.wave() as usize;
        let first = self.first as usize;
        let quad = matches!(
            op,
            Wave::QuadReadX
                | Wave::QuadReadY
                | Wave::QuadReadDiagonal
                | Wave::QuadReadLane
                | Wave::QuadAny
                | Wave::QuadAll
        );
        let size = if quad { 4 } else { size };
        let all = self.in_order();
        // Pixels that exist only for derivatives take part in squares, but not in waves.
        let counted: List<usize> = all
            .iter()
            .copied()
            .filter(|&t| quad || !self.helper[t])
            .collect();
        let equal = |s: &Strand, k: usize, x: usize, y: usize| {
            let same = scalar::binary(Op::Eq, to_compare(c, args)).map_or(0, |f| {
                f(to_compare(c, args), s.get(a + k, x), s.get(a + k, y))
            });
            same != 0 || x == y
        };
        let mut results: List<u64> = List::new();
        for &t in &all {
            let wave = (first + t) / size;
            let start = counted.partition_point(|&x| (first + x) / size < wave);
            let end = counted.partition_point(|&x| (first + x) / size <= wave);
            let members = &counted[start..end];
            let lane = |x: usize| (first + x) % size;
            // The thread with a number in the wave, if it takes part.
            let member = |l: usize| members.iter().copied().find(|&x| lane(x) == l);
            let flags = || members.iter().map(|&x| self.get(a, x) != 0);
            let mask = |of: &dyn Fn(usize) -> bool| {
                let on = members.iter().filter(|&&x| of(x));
                on.fold(0u128, |m, &x| m | 1 << lane(x))
            };
            let words = |m: u128| [0, 1, 2, 3].map(|k| (m >> (32 * k)) as u32 as u64);
            let number = |n: usize| scalar::cast(Scalar::U32, to, n as u64);
            let from = match op {
                Wave::ReadFirst => Some(members.first().copied()),
                Wave::ReadLane | Wave::Shuffle | Wave::QuadReadLane => {
                    Some(usize::try_from(self.get(b, t)).ok().and_then(member))
                }
                Wave::QuadReadX => Some(member(lane(t) ^ 1)),
                Wave::QuadReadY => Some(member(lane(t) ^ 2)),
                Wave::QuadReadDiagonal => Some(member(lane(t) ^ 3)),
                _ => None,
            };
            if let Some(from) = from {
                if from.is_none() {
                    w.event(Event::Undefined, i.loc);
                }
                results.extend((0..slots).map(|k| from.map_or(0, |x| self.get(a + k, x))));
                continue;
            }
            if let Some((with, before)) = combination(op) {
                let combine = scalar::binary(with, s);
                let Some(combine) = combine.filter(|_| s != Scalar::Bool) else {
                    return Err(crate::compute::unsupported(
                        i,
                        "a wave operation on this type",
                    ));
                };
                let used = match before {
                    true => &members[..members.partition_point(|&x| x < t)],
                    false => members,
                };
                results.extend((0..slots).map(|k| {
                    let values = used.iter().map(|&x| self.get(a + k, x));
                    values
                        .reduce(|x, y| combine(s, x, y))
                        .unwrap_or_else(|| neutral(op, s))
                }));
                continue;
            }
            match op {
                Wave::IsFirstLane => results.push((members.first() == Some(&t)) as u64),
                Wave::LaneCount => results.push(number(size)),
                Wave::LaneIndex => results.push(number(lane(t))),
                Wave::AnyTrue | Wave::QuadAny => results.push(flags().any(|f| f) as u64),
                Wave::AllTrue | Wave::QuadAll => results.push(flags().all(|f| f) as u64),
                Wave::CountTrue => results.push(number(flags().filter(|f| *f).count())),
                Wave::PrefixCountTrue => {
                    let before = members.iter().filter(|&&x| x < t && self.get(a, x) != 0);
                    results.push(number(before.count()));
                }
                Wave::Ballot => results.extend(
                    words(mask(&|x| self.get(a, x) != 0))
                        .into_iter()
                        .take(slots),
                ),
                Wave::Match => {
                    let same = |x: usize| (0..n).all(|k| equal(self, k, x, t));
                    results.extend(words(mask(&same)).into_iter().take(slots));
                }
                _ => {
                    let first = members.first().copied().unwrap_or(t);
                    let same = |k: usize| members.iter().all(|&x| equal(self, k, x, first));
                    if slots == n {
                        results.extend((0..n).map(|k| same(k) as u64));
                    } else {
                        results.push((0..n).all(same) as u64);
                    }
                }
            }
        }
        for (v, t) in results.chunks_exact(slots.max(1)).zip(&all) {
            for (k, &v) in v.iter().enumerate() {
                self.set(out + k, *t, v);
            }
        }
        Ok(())
    }

    pub fn print<P: Expanded>(
        &mut self,
        w: &mut World<P>,
        c: Code<P>,
        id: InstId,
    ) -> Result<(), Fault> {
        let args = c.body.args(id);
        let names = c.program.names;
        let place = |v: Val| {
            (
                self.slot(c, v),
                c.program.slots_of(c.body, v),
                c.program.type_of(c.body, v),
            )
        };
        let places: List<_> = args.iter().map(|&v| place(v)).collect();
        each!(self, t, {
            if self.helper[t] {
                continue;
            }
            let mut values = List::new();
            for &(slot, slots, ty) in places.iter().skip(1) {
                values.push(match ty {
                    Type::String => {
                        Arg::Text(Text::from(names.get(Name(self.get(slot, t) as u32))))
                    }
                    // Of a pointer only the address means something.
                    Type::Ptr { .. } => {
                        Arg::Numbers(Scalar::U64, List::from([self.get(slot + 1, t)]))
                    }
                    ty => {
                        let s = ty.scalar().unwrap_or(Scalar::U64);
                        Arg::Numbers(s, (0..slots).map(|k| self.get(slot + k, t)).collect())
                    }
                });
            }
            let format = names.get(Name(self.get(places[0].0, t) as u32));
            let before = self.printed[t].len();
            printf::format(&mut self.printed[t], format, &values);
            w.printed += (self.printed[t].len() - before) as u64;
            if w.printed > w.options.max_text {
                let what = "the shader prints more text than the host allows";
                let help = "print less, or raise the limit of the host";
                return Err(
                    crate::limit(slag_base::Span::at(c.body.insts[id].loc, 0), what)
                        .help(help)
                        .into(),
                );
            }
        });
        Ok(())
    }
}

/// The type in which values are compared.
fn to_compare<P: Expanded>(c: Code<P>, args: &[Val]) -> Scalar {
    let ty = args.first().map(|&v| c.program.type_of(c.body, v));
    ty.and_then(Type::scalar).unwrap_or(Scalar::U32)
}
