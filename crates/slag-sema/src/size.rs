//! What `sizeof` and `alignof` give for types whose size is the same on every target.
//!
//! The value can be a generic argument, so it has to be known before a target is chosen.
//! Upstream counts without the padding after the last field, unlike the layouts of memory.

use crate::world::*;
use slag_base::List;
use slag_ir::{Calc, Scalar, Term, TermId};

/// Bytes and alignment of a type.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Size {
    bytes: u64,
    align: u64,
}

/// How many types may lie in each other. More have no known size.
///
/// Structs that contain themselves are refused before, but arrays of arrays can go as deep as the source does.
const MAX_NESTED: u32 = 160;

const EMPTY: Size = Size { bytes: 0, align: 1 };

impl Size {
    fn then(self, next: Size) -> Option<Size> {
        let at = self.bytes.checked_next_multiple_of(next.align)?;
        Some(Size {
            bytes: at.checked_add(next.bytes)?,
            align: self.align.max(next.align),
        })
    }
    fn times(self, n: i64) -> Option<Size> {
        let n = u64::try_from(n).ok()?;
        let Some(before) = n.checked_sub(1) else {
            return Some(EMPTY);
        };
        let stride = self.bytes.checked_next_multiple_of(self.align)?;
        Some(Size {
            bytes: stride.checked_mul(before)?.checked_add(self.bytes)?,
            align: self.align,
        })
    }
}

impl World {
    /// The value of a term that asks something about types. It stays as it is when that depends on generic arguments or on the target.
    pub(crate) fn measured(&mut self, t: TermId) -> Res<TermId> {
        let Term::Calc { op, ty, args } = self.terms.get(t) else {
            return Ok(t);
        };
        let of = match (op, self.terms.list(args)) {
            (Calc::SizeOf | Calc::AlignOf, &[of]) if !self.is_open(of) => of,
            // Terms compare two types themselves, unless one of them had to wait for the program.
            (Calc::Same, &[a, b]) if !self.is_open(a) && !self.is_open(b) => {
                return Ok(self.terms.value(ty, (a == b) as u64));
            }
            _ => return Ok(t),
        };
        if self.is_endless(of)? {
            return Ok(t);
        }
        Ok(match self.size_of(of, 0)? {
            Some(s) => {
                let n = if op == Calc::SizeOf { s.bytes } else { s.align };
                self.terms.value(ty, n)
            }
            None => t,
        })
    }
    fn size_of(&mut self, t: TermId, depth: u32) -> Res<Option<Size>> {
        self.meter.work(1);
        if depth > MAX_NESTED {
            return Ok(None);
        }
        let depth = depth + 1;
        if let Some(s) = t.as_scalar() {
            let bytes = match s {
                Scalar::Bool => 1,
                s => s.bits() as u64 / 8,
            };
            return Ok(Some(Size {
                bytes,
                align: bytes,
            }));
        }
        if t == TermId::VOID {
            return Ok(Some(EMPTY));
        }
        if let Term::Norm { ty, .. } = self.terms.get(t) {
            return self.size_of(ty, depth);
        }
        let repeated = match self.as_vector(t).or_else(|| self.as_array(t)) {
            Some((elem, n)) => Some((elem, self.terms.as_int(n))),
            None => self.as_matrix(t).map(|[elem, rows, cols, _]| {
                let n = self.terms.as_int(rows).zip(self.terms.as_int(cols));
                (elem, n.and_then(|(r, c)| r.checked_mul(c)))
            }),
        };
        if let Some((elem, n)) = repeated {
            let elem = self.size_of(elem, depth)?;
            return Ok(elem.zip(n).and_then(|(e, n)| e.times(n)));
        }
        if let Some(inner) = self.optional_content(t) {
            let inner = self.size_of(inner, depth)?;
            return Ok(inner.and_then(|i| Size { bytes: 1, align: 1 }.then(i)));
        }
        if let Some(e) = self.is_enum(t) {
            let tag = self.tag_type(e)?;
            return self.size_of(tag, depth);
        }
        let Term::Ref { sym, args } = self.terms.get(t) else {
            return Ok(None);
        };
        if self.is_address_number(t) {
            return Ok(Some(Size { bytes: 8, align: 8 }));
        }
        let mut parts = List::new();
        if sym == self.known.tuple {
            let Term::Pack(items) = self.terms.get(self.terms.list(args)[0]) else {
                return Ok(None);
            };
            parts.extend_from_slice(self.terms.list(items));
        } else if self.kind(sym) == Kind::Struct && !self.magic.contains_key(&sym) {
            if let Some(b) = self.struct_base(sym)? {
                let ty = self.type_of(b)?;
                parts.push(self.fill(ty, args)?);
            }
            for f in self.fields_of(sym)? {
                let ty = self.type_of(f)?;
                parts.push(self.fill(ty, args)?);
            }
        } else {
            return Ok(None);
        }
        let mut size = Some(EMPTY);
        for p in parts {
            let next = self.size_of(p, depth)?;
            size = size.zip(next).and_then(|(a, b)| a.then(b));
        }
        Ok(size)
    }
}
