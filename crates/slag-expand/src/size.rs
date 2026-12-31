//! What `sizeof` and `alignof` give when that depends on the target, on a layout, or on generic arguments.
//!
//! These are upstream's numbers, not those of the memory of a buffer: nothing is added after the last field of a struct, unless the layout says so.
//! The checker measures the types that are the same everywhere, by the same rules as [`Rules::Scalar`] here.

use crate::Expansion;
use slag_base::{List, Map};
use slag_ir::*;
use slag_sema::{Res, World};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Size {
    bytes: u64,
    align: u64,
}

const NONE: Size = Size { bytes: 0, align: 1 };

/// How deeply types may be nested in each other.
const MAX_NESTED: u32 = 64;

/// How many structs may each have a length that is the size of the next one.
const MAX_WAITING: usize = 32;

/// What is known already. Structs can contain the same ones so often that nobody could count each of them.
type Known = Map<TypeId, Option<Size>>;

/// The size of an element, a field or a whole struct, as far as others see it.
fn as_part(rules: Rules, s: Size) -> Size {
    let padded = |align| Size {
        bytes: s.bytes.next_multiple_of(align),
        align,
    };
    match rules {
        Rules::Std140 => padded(s.align.next_multiple_of(16)),
        Rules::C => padded(s.align),
        _ => s,
    }
}

fn repeated(rules: Rules, elem: Size, count: u32) -> Option<Size> {
    let Some(before) = count.checked_sub(1) else {
        return Some(NONE);
    };
    let elem = as_part(rules, elem);
    let stride = elem.bytes.checked_next_multiple_of(elem.align)?;
    Some(Size {
        bytes: stride.checked_mul(before as u64)?.checked_add(elem.bytes)?,
        align: elem.align,
    })
}

fn scalar(rules: Rules, s: Scalar) -> Size {
    let bytes = match s {
        Scalar::Bool if rules == Rules::C => 1,
        Scalar::Bool => 4,
        s => s.bits() as u64 / 8,
    };
    Size {
        bytes,
        align: bytes,
    }
}

fn vector(rules: Rules, s: Scalar, n: u8) -> Size {
    let one = scalar(rules, s);
    let places = match rules {
        Rules::Std140 | Rules::Std430 => (n as u64).next_power_of_two(),
        _ => 1,
    };
    Size {
        bytes: one.bytes * n as u64,
        align: one.align * places,
    }
}

impl Expansion {
    /// The value of a term with [`Calc::SizeOf`] or [`Calc::AlignOf`] in it. `None` for other terms that are not known.
    pub(crate) fn measured(&mut self, w: &mut World, t: TermId, depth: u32) -> Res<Option<TermId>> {
        self.measure(w, t, false, depth)
    }
    /// `runs` says that the program may calculate the number while it runs, so targets may disagree about it.
    pub(crate) fn measure(
        &mut self,
        w: &mut World,
        t: TermId,
        runs: bool,
        depth: u32,
    ) -> Res<Option<TermId>> {
        w.meter.work(1);
        let Term::Calc { op, ty, args } = w.terms.get(t) else {
            return Ok(w.terms.as_int(t).map(|_| t));
        };
        let args = List::from(w.terms.list(args));
        if depth > MAX_NESTED {
            return Ok(None);
        }
        if matches!(op, Calc::SizeOf | Calc::AlignOf) {
            let rules = args.get(1).map_or(Rules::Scalar, |&l| self.rules(w, l));
            let size = match w.norm(args[0])? {
                // The other types without a value are empty.
                TermId::NULL => Some(Size { bytes: 8, align: 8 }),
                _ if self.waiting_structs() > MAX_WAITING => None,
                of => {
                    let is_handle = w.named_resource(of).is_some();
                    let of = self.ty(w, of)?;
                    self.finish_structs(w)?;
                    match is_handle && self.module.types.get(of).is_resource() {
                        // Where a handle is the resource itself, upstream still answers for the two numbers of the other targets.
                        // In a struct or an array it counts the resource, which needs a larger alignment.
                        true => Some(vector(rules, Scalar::U32, 2)),
                        false => self.size_of(rules, of, 0, &mut Map::new()),
                    }
                }
            };
            return Ok(size.map(|s| {
                let n = if op == Calc::SizeOf { s.bytes } else { s.align };
                w.terms.value(ty, n)
            }));
        }
        let mut known = List::new();
        for a in args {
            match self.measure(w, a, runs, depth + 1)? {
                Some(a) => known.push(a),
                None => return Ok(None),
            }
        }
        let t = w.terms.calc(op, ty, &known);
        Ok(match w.terms.as_int(t) {
            Some(_) => Some(t),
            None if runs => w.computed(t),
            None => None,
        })
    }
    fn size_of(&mut self, rules: Rules, t: TypeId, depth: u32, known: &mut Known) -> Option<Size> {
        // A struct can contain itself behind a pointer, but the pointer ends the calculation.
        if depth > MAX_NESTED {
            return None;
        }
        if let Some(&size) = known.get(&t) {
            return size;
        }
        let size = self.count(rules, t, depth + 1, known);
        known.insert(t, size);
        size
    }
    fn count(&mut self, rules: Rules, t: TypeId, depth: u32, known: &mut Known) -> Option<Size> {
        let address = Size { bytes: 8, align: 8 };
        Some(match self.module.types.get(t) {
            Type::Void => NONE,
            Type::Scalar(s) => scalar(rules, s),
            Type::Vector(s, n) => vector(rules, s, n),
            Type::Matrix {
                scalar,
                rows,
                cols,
                major,
            } => {
                let (count, n) = match major {
                    Major::Row => (rows, cols),
                    Major::Column => (cols, rows),
                };
                repeated(rules, vector(rules, scalar, n), count as u32)?
            }
            Type::CoopVec { scalar: s, len } => repeated(rules, scalar(rules, s), len)?,
            Type::Array { elem, len, .. } => {
                let elem = self.size_of(rules, elem, depth, known)?;
                repeated(rules, elem, len)?
            }
            // It contains something as long as the struct itself.
            Type::Struct(id) if self.is_open(id) => return None,
            Type::Struct(id) if let Some(bytes) = self.counted_size(id) => {
                as_part(rules, Size { bytes, align: 4 })
            }
            Type::Struct(id) => {
                let fields: List<TypeId> = self.module.structs[id]
                    .fields
                    .iter()
                    .map(|f| f.ty)
                    .collect();
                let (mut all, mut last) = (NONE, 1);
                for f in fields {
                    let one = self.size_of(rules, f, depth, known)?;
                    // What follows a value of several parts starts after its padding.
                    let whole = match rules {
                        Rules::C => true,
                        Rules::Std140 | Rules::Std430 => matches!(
                            self.module.types.get(f),
                            Type::Matrix { .. }
                                | Type::Array { .. }
                                | Type::CoopVec { .. }
                                | Type::Struct(_)
                        ),
                        _ => false,
                    };
                    let from = all.bytes.checked_next_multiple_of(last)?;
                    let at = from.checked_next_multiple_of(one.align)?;
                    all = Size {
                        bytes: at.checked_add(one.bytes)?,
                        align: all.align.max(one.align),
                    };
                    last = if whole { one.align } else { 1 };
                }
                as_part(rules, all)
            }
            Type::Ptr { .. } => address,
            Type::StructuredBuffer { .. } | Type::ByteBuffer { .. } => {
                // On a CPU a buffer is a pointer and a length.
                // A type can have a length that is such a size, so a run in the place of another target needs the answer of that target.
                match self.is_for_cpu() && self.program.target.stands_for.is_none() {
                    true => Size {
                        bytes: 16,
                        align: 8,
                    },
                    false => address,
                }
            }
            Type::Texture(_)
            | Type::Sampler { .. }
            | Type::ConstantBuffer { .. }
            | Type::AccelerationStructure => address,
            // Upstream declares them without fields.
            Type::RayQuery { .. } | Type::HitObject => NONE,
            _ => return None,
        })
    }
}
