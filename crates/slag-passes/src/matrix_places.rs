//! Cooperative matrices in memory, as Direct3D has them.
//!
//! In an array that threads share, Direct3D counts the numbers of the matrix, and everybody else counts the elements of the array.
//! What it does not have is only offered for other targets, but a host can leave out what the core library asks for.

use crate::facts::{Facts, Tables, split};
use crate::reduce;
use slag_base::{Diag, Diags, List, Span, Text, text};
use slag_ir::*;

/// Every matrix begins at a multiple of so many bytes, and so do its rows.
const STEP: u64 = 4;

/// What an instruction that moves a matrix says about its place.
struct Move {
    /// The bytes that its operands count.
    unit: u64,
    /// The bytes of a number of the matrix.
    own: u64,
}

fn type_of(t: &mut Tables<'_>, b: &Body<Mono>, v: Val) -> TypeId {
    match v.as_value() {
        Some(v) => b.values[v],
        None => Facts::<Mono>::const_ty(t, v),
    }
}

/// The bytes of something that consists of numbers of one type, and this type.
///
/// A vector with three numbers is not among it, because compilers do not agree on its size.
fn numbers_in(t: &Tables<'_>, ty: TypeId) -> Option<(u64, Scalar)> {
    match t.types.get(ty) {
        Type::Array { elem, len, .. } => {
            let (size, s) = numbers_in(t, elem)?;
            Some((size.saturating_mul(len.into()), s))
        }
        ty => {
            let (s, n) = (ty.scalar()?, ty.width()?);
            let is_number = s != Scalar::Bool && matches!(n, 1 | 2 | 4);
            is_number.then_some((u64::from(s.bits() / 8 * n), s))
        }
    }
}

/// How the operands of an instruction count, or why Direct3D does not have it, and what to write instead.
fn look_at(t: &mut Tables<'_>, b: &Body<Mono>, id: InstId) -> Result<Option<Move>, (Text, Text)> {
    let (inst, args) = (&b.insts[id], b.args(id));
    let moves = matches!(inst.op, Op::CoopMatLoad | Op::CoopMatStore);
    if !moves && !matches!(inst.op, Op::CoopMul | Op::CoopOuter | Op::CoopSum) {
        return Ok(None);
    }
    let elsewhere = || {
        let what = "Direct3D has cooperative matrices only in byte-address buffers and in 'groupshared' arrays of numbers";
        let help = "use a 'ByteAddressBuffer' or an 'RWByteAddressBuffer'";
        (what.into(), help.into())
    };
    let types: List<Type> = args
        .iter()
        .map(|&a| {
            let ty = type_of(t, b, a);
            t.types.get(ty)
        })
        .collect();
    let is_list = |t: &Type| matches!(t, Type::StructuredBuffer { .. });
    if types.iter().any(is_list) {
        return Err(elsewhere());
    }
    let whole = match inst.results.first() {
        Some(r) => t.types.get(b.values[r]),
        None => *types.last().unwrap_or(&Type::Void),
    };
    let Type::CoopMat {
        scalar, rows, cols, ..
    } = whole
    else {
        return Ok(None);
    };
    let own = u64::from(scalar.bits() / 8);
    let mut found = Move { unit: own, own };
    if let Type::Ptr {
        to,
        space: Space::Shared,
    } = types[0]
    {
        // An address of one element stands for all after it.
        let (elem, len) = match t.types.get(to) {
            Type::Array { elem, len, .. } => (elem, Some(len)),
            _ => (to, None),
        };
        let Some((size, held)) = numbers_in(t, elem) else {
            return Err(elsewhere());
        };
        // Whole numbers can hold the bits of every matrix, all others only their own.
        if !held.is_int() && held != scalar {
            let (own, held) = (scalar.name(), held.name());
            let what = text!(
                "Direct3D cannot move a cooperative matrix of '{own}' to or from a 'groupshared' array of '{held}'"
            );
            let help = match scalar.is_int() {
                true => text!("declare the array with '{own}'"),
                false => text!("declare the array with '{own}' or 'uint'"),
            };
            return Err((what, help));
        }
        let needed = u64::from(rows) * u64::from(cols) * own;
        let room = len.map(|n| size.saturating_mul(n.into()));
        if let Some(room) = room.filter(|&r| r < needed) {
            let what = text!(
                "a cooperative matrix with {rows} rows and {cols} columns of '{}' needs {needed} bytes, but this array has only {room}",
                scalar.name()
            );
            return Err((what, "make the array longer".into()));
        }
        found.unit = size;
    }
    let bytes = |t: &Tables<'_>, k: usize| {
        let n = Facts::<Mono>::number(t, args[k])?;
        Some(n.saturating_mul(found.unit)).filter(|n| !n.is_multiple_of(STEP))
    };
    let help = || "Direct3D moves matrices only in steps of 4 bytes".into();
    if let Some(n) = bytes(t, 1) {
        let what = text!(
            "a cooperative matrix cannot begin at byte {n} in Direct3D, which is no multiple of {STEP}"
        );
        return Err((what, help()));
    }
    if let Some(n) = bytes(t, 2) {
        let what = text!(
            "the lines of a cooperative matrix cannot be {n} bytes apart in Direct3D, which is no multiple of {STEP}"
        );
        return Err((what, help()));
    }
    Ok(Some(found))
}

/// Reports matrices that lie where Direct3D cannot have them.
pub fn check(m: &mut Module<Mono>, order: &[FuncId], diags: &mut Diags) {
    let (mut t, funcs) = split(m);
    for &f in order {
        let b = &funcs[f].body;
        for i in b.walk() {
            if let Err((what, help)) = look_at(&mut t, b, i) {
                let place = Span::at(b.insts[i].loc, 1);
                diags.push(Diag::error(55204, place, what).help(help));
            }
        }
    }
}

/// Lets the operands of all instructions count the numbers of their matrices.
pub fn count_numbers(m: &mut Module<Mono>, order: &[FuncId]) {
    let (mut t, funcs) = split(m);
    for &f in order {
        let b = &funcs[f].body;
        let counts = |t: &mut Tables<'_>, i| {
            let found = look_at(t, b, i).ok().flatten();
            found.is_some_and(|m| m.unit != m.own)
        };
        if b.walk().iter().any(|&i| counts(&mut t, i)) {
            funcs[f].body = Copier::run(b, &mut Count { t: &mut t });
        }
    }
}

struct Count<'a, 'b> {
    t: &'a mut Tables<'b>,
}

type C<'a, 'b> = &'a mut Copier<'b, Mono, Mono>;

impl Count<'_, '_> {
    /// Turns a number of elements into one of numbers. Where that has a rest, the place is one that Direct3D does not allow.
    fn scaled(&mut self, c: C<'_, '_>, n: Val, of: &Move) -> Val {
        let common = gcd(of.unit, of.own);
        let ty = Facts::<Mono>::ty_of(self.t, &c.out, n);
        let mut n = n;
        for (op, by) in [(Op::Mul, of.unit / common), (Op::Div, of.own / common)] {
            if by != 1 {
                let by = Facts::<Mono>::uint(self.t, by as u32);
                n = reduce::val(self.t, &mut c.out, op, 0, &[n, by], ty);
            }
        }
        n
    }
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

impl Edit<Mono, Mono> for Count<'_, '_> {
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
        let Ok(Some(of)) = look_at(self.t, c.src, id) else {
            return false;
        };
        if of.unit == of.own {
            return false;
        }
        let i = c.src.insts[id];
        let mut args: List<Val> = c.vals(c.src.args(id), self);
        for k in [1, 2] {
            args[k] = self.scaled(c, args[k], &of);
        }
        let results: List<TypeId> = i.results.iter().map(|r| c.src.values[r]).collect();
        let new = c.out.emit(i.op, i.data, &args, &results);
        c.out.set_flags(new, i.flags);
        for (old, new) in i.results.iter().zip(c.out.results(new).iter()) {
            c.map(old, Val::value(new));
        }
        true
    }
}
