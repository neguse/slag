//! Instructions that compute a value from values.

use super::Emitter;
use super::expr::{Component, Expr, Prec};
use super::literal;
use super::memory::{Abi, Stored};
use super::spelling::{DERIVATIVES, FUNCTIONS, For};
use super::types::{kind_name, vector_name};
use slag_base::{List, Table, Text, text};
use slag_ir::*;

pub const LETTERS: [&str; 4] = ["x", "y", "z", "w"];

pub fn swizzle_text(s: Swizzle) -> Text {
    let mut t = Text::new();
    for c in s.iter() {
        t.push_str(LETTERS[c as usize]);
    }
    t
}

/// Aggregates with more elements than this are not written out.
const MAX_ELEMENTS: u32 = 4096;

/// The operators, with the languages in which they work on whole matrices.
fn operator(op: Op) -> Option<(&'static str, Prec)> {
    Some(match op {
        Op::Add => ("+", Prec::Additive),
        Op::Sub => ("-", Prec::Additive),
        Op::Mul => ("*", Prec::Multiplicative),
        Op::Div => ("/", Prec::Multiplicative),
        Op::Rem => ("%", Prec::Multiplicative),
        Op::BitAnd => ("&", Prec::BitAnd),
        Op::BitOr => ("|", Prec::BitOr),
        Op::BitXor => ("^", Prec::BitXor),
        Op::Shl => ("<<", Prec::Shift),
        Op::Shr => (">>", Prec::Shift),
        Op::And => ("&&", Prec::And),
        Op::Or => ("||", Prec::Or),
        Op::Eq => ("==", Prec::Equality),
        Op::Ne => ("!=", Prec::Equality),
        Op::Lt => ("<", Prec::Relational),
        Op::Le => ("<=", Prec::Relational),
        Op::Gt => (">", Prec::Relational),
        Op::Ge => (">=", Prec::Relational),
        _ => return None,
    })
}

/// GLSL compares vectors with functions.
fn glsl_comparison(op: Op) -> Option<&'static str> {
    Some(match op {
        Op::Eq => "equal",
        Op::Ne => "notEqual",
        Op::Lt => "lessThan",
        Op::Le => "lessThanEqual",
        Op::Gt => "greaterThan",
        Op::Ge => "greaterThanEqual",
        _ => return None,
    })
}

/// Whether the language has a version of a function for `double`.
fn takes_double(lang: Lang, op: Op) -> bool {
    if lang == Lang::Glsl {
        return !matches!(
            op,
            Op::Exp
                | Op::Exp2
                | Op::Exp10
                | Op::Log
                | Op::Log2
                | Op::Log10
                | Op::Sin
                | Op::Cos
                | Op::Tan
                | Op::Asin
                | Op::Acos
                | Op::Atan
                | Op::Sinh
                | Op::Cosh
                | Op::Tanh
                | Op::Asinh
                | Op::Acosh
                | Op::Atanh
                | Op::Degrees
                | Op::Radians
                | Op::Pow
                | Op::Atan2
        );
    }
    lang != Lang::Hlsl
        || matches!(
            op,
            Op::Abs
                | Op::Sign
                | Op::Rcp
                | Op::Saturate
                | Op::Min
                | Op::Max
                | Op::Clamp
                | Op::Mad
                | Op::Fma
                | Op::Dot
                | Op::MatMul
                | Op::Transpose
        )
}

/// Whether the instruction treats every element alike, so that a matrix can be handled row by row.
fn is_elementwise(op: Op) -> bool {
    operator(op).is_some()
        || matches!(op, Op::Neg | Op::Not | Op::BitNot | Op::Cast | Op::Select)
        || matches!(op, Op::Ddx | Op::Ddy | Op::Fwidth)
        || op as u16 >= Op::Abs as u16 && op as u16 <= Op::SmoothStep as u16
}

fn is_matrix(t: Type) -> bool {
    matches!(t, Type::Matrix { .. })
}

/// The type of a row of a matrix, or the type itself.
fn row(t: Type) -> Type {
    match t {
        Type::Matrix { scalar, cols, .. } => Type::Vector(scalar, cols),
        t => t,
    }
}

/// A type with elements of another kind.
pub fn with_scalar(t: Type, to: Scalar) -> Type {
    match t {
        Type::Scalar(_) => Type::Scalar(to),
        Type::Vector(_, n) => Type::Vector(to, n),
        Type::CoopVec { len, .. } => Type::CoopVec { scalar: to, len },
        Type::Matrix {
            rows, cols, major, ..
        } => Type::Matrix {
            scalar: to,
            rows,
            cols,
            major,
        },
        t => t,
    }
}

impl Emitter<'_> {
    fn slot(&self) -> usize {
        match self.lang {
            Lang::Metal => 0,
            Lang::Wgsl => 1,
            Lang::Hlsl => 2,
            _ => 3,
        }
    }

    /// Whether the language has the operator for whole matrices.
    fn has_matrix_operator(&self, op: Op) -> bool {
        match self.lang {
            Lang::Hlsl => true,
            Lang::Glsl => matches!(
                op,
                Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Neg | Op::Cast
            ),
            _ => matches!(op, Op::Add | Op::Sub | Op::Neg | Op::Cast),
        }
    }

    /// The text for an operation from the table.
    fn spelling(&self, op: Op, args: &[Type]) -> Option<&'static str> {
        let first = *args.first()?;
        let s = first.scalar()?;
        let row = FUNCTIONS.iter().find(|(o, f, _)| {
            *o == op
                && match f {
                    For::All => true,
                    For::Int => s.is_int(),
                    For::Signed => s.is_signed(),
                    For::Other => s.is_int() && s.bits() != 32,
                    For::OtherSigned => s.is_signed() && s.bits() != 32,
                    For::One => matches!(first, Type::Scalar(_)),
                    For::Double => s == Scalar::F64,
                    For::IntExponent => args
                        .get(1)
                        .and_then(|t| t.scalar())
                        .is_some_and(Scalar::is_int),
                }
        })?;
        Some(row.2[self.slot()])
    }

    /// Whether the text of the instruction contains an operand more than once.
    pub fn repeats(
        &self,
        body: &Body<Target>,
        defs: &Table<ValueId, Option<InstId>>,
        i: InstId,
        k: usize,
    ) -> bool {
        let inst = &body.insts[i];
        let ty = |k: usize| self.val_type(body, body.args(i)[k]);
        let first = body.args(i).first().map(|_| ty(0));
        if first.is_some_and(is_matrix)
            && is_elementwise(inst.op)
            && !self.has_matrix_operator(inst.op)
        {
            return true;
        }
        match inst.op {
            // What a program writes there can stand anywhere in its text.
            Op::Native | Op::NativeRead => {
                Native::of(self.names, inst).is_some_and(|c| c.uses(k as u32) > 1)
            }
            // A place can be indexed as it is, and so can a part of something.
            // The text of another value would be computed for one element.
            Op::Elem => {
                k == 0
                    && !body.args(i)[0].as_value().is_some_and(|v| {
                        defs[v].is_some_and(|d| matches!(body.insts[d].op, Op::Load | Op::Elem))
                            || matches!(ty(0), Type::Vector(..))
                    })
            }
            // The same holds for a new struct of which only one field is wanted.
            Op::Field => (body.args(i)[0].as_value())
                .and_then(|v| defs[v])
                .is_some_and(|d| body.insts[d].op == Op::Make),
            Op::Splat => match body.result(i).map(|v| self.m.ty(body.values[v])) {
                Some(Type::Matrix { .. }) => self.lang != Lang::Hlsl,
                Some(Type::Array { .. }) => true,
                _ => false,
            },
            Op::Rem => self.lang == Lang::Glsl && !ty(0).scalar().is_some_and(Scalar::is_unsigned),
            Op::Dot => {
                !ty(0).is_float()
                    && matches!(ty(0), Type::Vector(..))
                    && matches!(self.lang, Lang::Metal | Lang::Glsl)
            }
            Op::IsFinite => self.lang == Lang::Glsl,
            Op::F32ToF16 | Op::F16ToF32 => {
                matches!(self.lang, Lang::Wgsl | Lang::Glsl) && matches!(ty(0), Type::Vector(..))
            }
            Op::BitCast => {
                // Every component is written by itself if their sizes differ, and in HLSL also those of `double`.
                let to = body.result(i).map(|v| self.m.ty(body.values[v]));
                let bits = |t: Type| t.scalar().map(Scalar::bits);
                let apart = to.is_some_and(|to| bits(ty(0)) != bits(to));
                let double = matches!(ty(0), Type::Vector(..)) && bits(ty(0)) == Some(64);
                match self.lang {
                    Lang::Hlsl => apart || double,
                    Lang::Glsl => apart && ty(0) != Type::Vector(Scalar::U32, 2),
                    _ => false,
                }
            }
            Op::MulWide | Op::Modf | Op::Frexp => true,
            Op::StoreSwizzle | Op::WithSwizzle => {
                self.lang == Lang::Wgsl && k == 1 && Swizzle(inst.data).len() > 1
            }
            Op::TexSample | Op::TexGather | Op::TexLoad | Op::TexStore | Op::TexAtomic => {
                self.texture_repeats(body, i, k)
            }
            Op::ByteLoad | Op::ByteStore | Op::BytePtr => self.bytes_repeat(body, i, k),
            Op::Atomic | Op::Wave => self.threads_repeat(body, i, k),
            op => {
                // Everything that has a spelling is about a few operands. A new list can have very many, and this is asked for each.
                let types: List<Type> = (body.args(i).iter().take(4))
                    .map(|&a| self.val_type(body, a))
                    .collect();
                let Some(t) = self.spelling(op, &types) else {
                    return false;
                };
                let name = ["$0", "$1", "$2", "$3"].get(k).copied().unwrap_or("$9");
                t.matches(name).count() > 1
            }
        }
    }

    /// Whether the result can only be made by a statement.
    pub fn needs_statement(&self, body: &Body<Target>, i: InstId) -> bool {
        let result = body.result(i).map(|v| self.m.ty(body.values[v]));
        match body.insts[i].op {
            Op::WithField | Op::WithElem | Op::WithSwizzle => true,
            Op::Select => {
                let aggregate = matches!(result, Some(Type::Array { .. } | Type::Struct(_)));
                self.lang == Lang::Wgsl && (aggregate || result.is_some_and(is_matrix))
                    || self.lang == Lang::Hlsl && aggregate
            }
            Op::TexSize | Op::TexLevels | Op::TexSamples | Op::BufLen => self.lang == Lang::Hlsl,
            _ => false,
        }
    }

    // Parts of values and places.

    /// A part of a place, whose address has the type `ty`.
    ///
    /// Metal has the pointers in a struct as pointers, but behind another pointer they are only numbers.
    /// So the address of such a field is no pointer that slag could store or pass as it is.
    fn part_of(&self, e: Expr, ty: TypeId) -> Expr {
        let is_other = |to| !e.stored.address && self.leads_to_pointers(to);
        let cast = match self.m.ty(ty) {
            Type::Ptr {
                to,
                space: Space::Device,
            } if is_other(to) => Some(ty),
            _ => None,
        };
        let how = Stored { cast, ..e.stored };
        e.stored(how)
    }

    pub fn field(&mut self, base: &Expr, ty: Type, field: u32) -> Expr {
        let Type::Struct(s) = ty else {
            return base.clone();
        };
        let name = self.field_name(s, field);
        let how = self.field_stored(s, field, base.stored);
        if let Some(member) = self.spread_member(base, field) {
            return member.stored(how);
        }
        base.member(self.lang, &name).stored(how)
    }

    /// The text of an index, which is always between brackets.
    pub fn index_text(&mut self, e: &Expr, v: Val) -> Text {
        let ty = self.val_type(self.body(), v);
        if self.lang == Lang::Glsl && ty.scalar().is_some_and(|s| s.bits() != 32) {
            // GLSL has only 32-bit indices.
            return text!("uint({})", e.text);
        }
        if &*e.text == "uint(gl_InvocationID)" {
            // A hull shader may write only its own control point, and compilers want exactly this text as a proof.
            return "gl_InvocationID".into();
        }
        e.text.clone()
    }

    pub fn element_of(&mut self, base: &Expr, ty: Type, index: &Expr, v: Val) -> Expr {
        let known = v
            .as_const::<ConstId>()
            .and_then(|c| match self.m.consts.get(c) {
                Const::Scalar(_, n) => Some(*n),
                _ => None,
            });
        if let Some(name) = base.stored.each {
            let i = self.index_text(index, v);
            return base.index(&i).member(self.lang, name).stored(Stored {
                each: None,
                ..base.stored
            });
        }
        if matches!(ty, Type::Vector(..))
            && let Some(letter) = known.and_then(|n| LETTERS.get(n as usize))
        {
            let mut e = base.member(self.lang, letter);
            // `p->x` would be right as well, but a vector behind a pointer is read more easily with a star.
            if let Some(p) = base.pointer() {
                e.text = text!("(*{p}).{letter}");
            }
            return e.stored(base.stored);
        }
        let i = match (ty, known) {
            (Type::LateArray { len, .. }, Some(n)) if self.lang == Lang::Glsl => {
                self.late_index(len, n)
            }
            _ => self.index_text(index, v),
        };
        if let Some(e) = Self::fill_hole(base, &i) {
            return e;
        }
        let mut e = base.index(&i);
        if let Type::Array { elem, stride, .. }
        | Type::LateArray { elem, stride, .. }
        | Type::RuntimeArray { elem, stride } = ty
            && !self.m.ty(elem).is_resource()
        {
            let member = self.element(elem, stride, base.stored).member;
            e.text.push_str(&member);
        }
        if self.lang == Lang::Hlsl && matches!(ty, Type::Matrix { cols: 1, .. }) {
            // The row is a vector of one there, which is no number as an index or in a `switch`.
            e.text.push_str(".x");
        }
        e.stored(base.stored)
    }

    // Constants.

    pub fn constant(&mut self, c: ConstId) -> Expr {
        let m = self.m;
        match m.consts.get(c) {
            Const::Scalar(s, bits) => self.number(*s, *bits),
            Const::Zero(t) | Const::Undef(t) => self.zero(*t),
            Const::Global(g) => self.global(*g),
            Const::Calc { op, ty, args } => {
                let parts: List<Expr> = args.iter().map(|&a| self.constant(a)).collect();
                if *op == Op::Load {
                    return parts[0].clone();
                }
                let types: List<Type> = args.iter().map(|&a| self.const_type(a)).collect();
                self.compute(*op, 0, &parts, &types, m.ty(*ty))
            }
            Const::String(n) => {
                let mut t = Text::from("\"");
                for c in self.names.get(*n).chars() {
                    match c {
                        '\n' => t.push_str("\\n"),
                        '\t' => t.push_str("\\t"),
                        '"' | '\\' => {
                            t.push('\\');
                            t.push(c);
                        }
                        c if (c as u32) < 32 => t.push_str(&text!("\\{:03o}", c as u32)),
                        c => t.push(c),
                    }
                }
                t.push('"');
                Expr::atom(t)
            }
            Const::Composite(t, _) if self.is_many_zeros(c) => self.zero(*t),
            Const::Composite(t, parts) => {
                let ty = m.ty(*t);
                if matches!(ty, Type::Vector(..) | Type::CoopVec { .. })
                    && parts.iter().all(|p| *p == parts[0])
                {
                    let e = self.constant(parts[0]);
                    return self.fill(ty, &e);
                }
                let parts: List<Expr> = parts.iter().map(|&p| self.constant(p)).collect();
                self.make(*t, &parts)
            }
        }
    }

    fn number(&mut self, s: Scalar, bits: u64) -> Expr {
        self.shape_name(Type::Scalar(s));
        if !s.is_float() || s.float_value(bits).is_finite() {
            return literal::scalar(self.lang, s, bits);
        }
        let x = s.float_value(bits);
        if self.lang == Lang::Wgsl {
            // A constant expression must be finite, so the bits go through a function.
            let f = self.helper("float_from_bits", |name| {
                text!("fn {name}(bits : u32) -> f32\n{{\n    return bitcast<f32>(bits);\n}}\n")
            });
            let bits = (x as f32).to_bits();
            let e = Expr::atom(text!("{f}(u32({bits}))"));
            return if s == Scalar::F16 {
                Expr::call("f16", &[e.text])
            } else {
                e
            };
        }
        if x.is_infinite() {
            let one = literal::float(self.lang, s, if x > 0.0 { 1.0 } else { -1.0 });
            let zero = literal::float(self.lang, s, 0.0);
            // It is one number for whoever reads the code, so nothing around it can tear it apart.
            return Expr::atom(text!("({} / {})", one.text, zero.text));
        }
        // The bits are kept, because `0.0 / 0.0` gives a NaN with another sign on some machines.
        let t = match (self.lang, s) {
            (Lang::Metal, Scalar::F16) => text!("as_type<half>(ushort({bits}))"),
            (Lang::Metal, _) => text!("as_type<float>({bits}U)"),
            // Older shader models know no bits of small numbers, and what is no number stays none when it is rounded.
            (Lang::Hlsl, Scalar::F16) => {
                let wide = (bits & 0x8000) << 16 | 0x7f80_0000 | (bits & 0x3ff) << 13;
                text!("half(asfloat({wide}U))")
            }
            (Lang::Hlsl, Scalar::F64) => {
                text!("asdouble({}U, {}U)", bits as u32, bits >> 32)
            }
            (Lang::Hlsl, _) => text!("asfloat({bits}U)"),
            (_, Scalar::F16) => text!("uint16BitsToFloat16(uint16_t({bits}))"),
            (_, Scalar::F64) => {
                text!("packDouble2x32(uvec2({}U, {}U))", bits as u32, bits >> 32)
            }
            _ => text!("uintBitsToFloat({bits}U)"),
        };
        if self.lang == Lang::Glsl && s == Scalar::F16 {
            self.extension("GL_EXT_shader_explicit_arithmetic_types_int16");
        }
        Expr::atom(t)
    }

    /// The value whose bits are all zero.
    pub fn zero(&mut self, t: TypeId) -> Expr {
        let ty = self.m.ty(t);
        match ty {
            Type::Scalar(s) => self.number(s, 0),
            Type::Vector(s, _)
            | Type::CoopVec { scalar: s, .. }
            | Type::CoopMat { scalar: s, .. } => {
                let zero = self.number(s, 0);
                self.fill(ty, &zero)
            }
            Type::Matrix { scalar, .. } => {
                // Zero on the diagonal and zero elsewhere.
                let zero = self.number(scalar, 0);
                let name = self.type_name(t);
                match self.lang {
                    Lang::Wgsl => Expr::atom(text!("{name}()")),
                    Lang::Hlsl => Expr::new(text!("({name}){}", zero.text), Prec::Prefix),
                    _ => Expr::call(&name, &[zero.text]),
                }
            }
            Type::Ptr { .. } if self.lang == Lang::Metal => {
                let name = self.type_name(t);
                self.held(Expr::new(text!("({name})0"), Prec::Prefix), t)
            }
            Type::Ptr { .. } if self.lang == Lang::Glsl => {
                let name = self.type_name(t);
                let number = self.shape_name(Type::Scalar(Scalar::U64));
                self.held(
                    Expr::call(&name, &[Expr::call(&number, &["0".into()]).text]),
                    t,
                )
            }
            Type::Array { .. } if self.lists_zeros(t) => self.written_zero(t),
            // Nothing but a function makes a cooperative matrix.
            Type::Array { .. } | Type::Struct(_) if self.extents[t].has_matrix => {
                self.written_zero(t)
            }
            _ if self.lang == Lang::Glsl && (self.is_late(t) || self.is_long(t)) => {
                self.late_zero(t)
            }
            Type::Array { .. } | Type::LateArray { .. } | Type::Struct(_) => {
                let name = self.type_name(t);
                match self.lang {
                    Lang::Metal => Expr::atom(text!("{name}{{}}")),
                    Lang::Wgsl => Expr::atom(text!("{name}()")),
                    Lang::Hlsl => Expr::new(text!("({name})0"), Prec::Prefix),
                    _ => self.written_zero(t),
                }
            }
            t => {
                self.unsupported(format_args!("a value of all zeros for {}", kind_name(t)));
                Expr::atom("0")
            }
        }
    }
    /// Whether an array of zeros is a list in HLSL, which can stand only in a declaration.
    ///
    /// The cast that is shorter for a long array is not enough for an array of arrays, because
    /// compilers do not agree on which size comes first in its type.
    pub fn lists_zeros(&self, t: TypeId) -> bool {
        let Type::Array { elem, len, .. } = self.m.ty(t) else {
            return false;
        };
        let nested = matches!(self.m.ty(elem), Type::Array { .. });
        self.lang == Lang::Hlsl && (len <= 16 || nested) && self.extents[t].parts <= MAX_ELEMENTS
    }
    /// Whether something has so many numbers that they are not written one by one.
    fn is_long(&self, t: TypeId) -> bool {
        self.extents[t].parts > MAX_ELEMENTS
    }
    /// Whether a constant is so many zeros that GLSL needs a short form for them.
    pub fn is_many_zeros(&self, c: ConstId) -> bool {
        self.lang == Lang::Glsl
            && match self.m.consts.get(c) {
                Const::Zero(t) => self.is_long(*t),
                // A list alone in a struct is all that the struct has.
                Const::Composite(_, parts) => match parts[..] {
                    [one] => self.is_many_zeros(one),
                    _ => false,
                },
                _ => false,
            }
    }
    /// Whether some part of a constant is that many zeros. A function gives them, so GLSL takes no `const` before the constant.
    fn has_many_zeros(&self, c: ConstId) -> bool {
        self.is_many_zeros(c)
            || matches!(self.m.consts.get(c), Const::Composite(_, parts) if parts.iter().any(|&p| self.has_many_zeros(p)))
    }
    /// A zero without a short form, whose every part is written.
    fn written_zero(&mut self, t: TypeId) -> Expr {
        let m = self.m;
        if self.is_long(t) {
            let what = text!("a large value of all zeros in {}", self.lang.title());
            self.unsupported(what);
            return Expr::atom("0");
        }
        let parts: List<Expr> = match m.ty(t) {
            Type::Array { elem, len, .. } => (0..len).map(|_| self.zero(elem)).collect(),
            Type::Struct(s) => m.structs[s]
                .fields
                .iter()
                .map(|f| self.zero(f.ty))
                .collect(),
            _ => List::new(),
        };
        self.make(t, &parts)
    }

    // Construction.

    /// A vector or matrix whose elements are all `x`.
    fn fill(&mut self, ty: Type, x: &Expr) -> Expr {
        if matches!(ty, Type::CoopMat { .. }) {
            return self.filled_matrix(ty, x);
        }
        let name = self.shape_name(ty);
        let mut e = match (self.lang, ty) {
            (Lang::Hlsl, _) => Expr::new(text!("({name}){}", x.at(Prec::Prefix)), Prec::Prefix),
            (_, Type::Matrix { rows, .. }) => {
                // One argument would fill only the diagonal.
                let r = self.fill(row(ty), x);
                let rows: List<Text> = (0..rows).map(|_| r.text.clone()).collect();
                Expr::call(&name, &rows)
            }
            _ => Expr::call(&name, &[x.arg(self.lang)]),
        };
        if matches!(self.lang, Lang::Hlsl | Lang::Glsl) {
            e.filled_with = Some((x.text.clone(), x.prec));
        }
        e
    }

    /// A value from its parts.
    pub fn make(&mut self, t: TypeId, parts: &[Expr]) -> Expr {
        let ty = self.m.ty(t);
        let name = self.type_name(t);
        // A list inside a list has no parentheses, although it has none of the ranks of an operator.
        let mut args: List<Text> = List::new();
        for (k, p) in parts.iter().enumerate() {
            let part = match ty {
                Type::Struct(s) => self.m.structs[s].fields.get(k).map(|f| f.ty),
                Type::Array { elem, .. } => Some(elem),
                _ => None,
            };
            args.push(match part {
                Some(t) if matches!(self.m.ty(t), Type::Ptr { .. }) => self.address(p),
                Some(t) if self.extents[t].has_list && p.prec != Prec::Braces => {
                    let text = p.arg(self.lang);
                    self.handed_over(t, text)
                }
                _ if p.prec == Prec::Braces => p.text.clone(),
                _ => p.arg(self.lang),
            });
        }
        if let Type::Struct(s) = ty {
            self.fill_gaps(s, &mut args);
        }
        let list = |args: &[Text], open: &str, close: &str| {
            let mut e = Expr::call(open, args);
            // `call` puts parentheses, and a list has braces.
            let inner = e.text.len() - open.len() - 1;
            let t = Text::from(&e.text[open.len() + 1..open.len() + inner]);
            e.text = text!("{open}{{ {t} }}{close}");
            e
        };
        match (self.lang, ty) {
            (_, Type::Vector(..) | Type::Matrix { .. } | Type::CoopVec { .. }) => {
                Expr::call(&name, &args)
            }
            (Lang::Metal, _) => list(&args, &name, ""),
            (Lang::Hlsl, _) => {
                let mut e = list(&args, "", "");
                e.prec = Prec::Braces;
                e
            }
            _ => Expr::call(&name, &args),
        }
    }

    // Instructions.

    /// The text of an instruction with one result, or of a statement without one.
    pub fn instruction(&mut self, i: InstId, args: &[Expr]) -> Expr {
        let body = self.body();
        let inst = &body.insts[i];
        let result = body.result(i).map(|v| body.values[v]);
        let types: List<Type> = body
            .args(i)
            .iter()
            .map(|&a| self.val_type(body, a))
            .collect();
        let t = result.map_or(Type::Void, |t| self.m.ty(t));
        self.ray_flags(i);
        let is_whole = |t: &Type| matches!(t, Type::CoopMat { .. });
        match inst.op {
            Op::Elem | Op::Cast if types.first().is_some_and(is_whole) => {
                self.matrix(i, args, &types, t)
            }
            Op::CoopMatLoad
            | Op::CoopMatStore
            | Op::CoopMatMulAdd
            | Op::CoopMatLength
            | Op::CoopMatTranspose
            | Op::CoopMatReduce
            | Op::CoopMatMap
            | Op::CoopMatElem
            | Op::CoopMatPlace
            | Op::TensorNew
            | Op::TensorSet
            | Op::TensorLoad
            | Op::TensorDecode
            | Op::TensorStore
            | Op::TensorPlace => self.matrix(i, args, &types, t),
            Op::Load => self.load(&args[0], result.expect("a load has a result")),
            Op::FieldPtr => {
                let Type::Ptr { to, .. } = types[0] else {
                    return args[0].clone();
                };
                let e = self.field(&args[0], self.m.ty(to), inst.data);
                self.part_of(e, result.expect("an address has a type"))
            }
            Op::Field => {
                let e = self.field(&args[0], types[0], inst.data);
                self.load(&e, result.expect("a field has a type"))
            }
            // Only HLSL has the vertices and primitives of a mesh as arrays that can be written piece by piece.
            Op::OutletPtr => args[0].index(&args[1].text),
            Op::ElemPtr => {
                let Type::Ptr { to, .. } = types[0] else {
                    return args[0].clone();
                };
                let mut e = self.element_of(&args[0], self.m.ty(to), &args[1], body.args(i)[1]);
                if self.lang == Lang::Metal && matches!(self.m.ty(to), Type::Vector(..)) {
                    e.component = Some(Component {
                        vector: args[0].primary(),
                        of: types[0],
                        index: (args[1].text.clone(), args[1].prec),
                        is_packed: args[0].stored.packed,
                    });
                }
                self.part_of(e, result.expect("an address has a type"))
            }
            Op::Elem => {
                let mut base = args[0].clone();
                if let Some(c) = body.args(i)[0].as_const::<ConstId>()
                    && matches!(types[0], Type::Array { .. })
                {
                    base = Expr::atom(self.named_constant(c));
                }
                let e = self.element_of(&base, types[0], &args[1], body.args(i)[1]);
                self.load(&e, result.expect("an element has a type"))
            }
            Op::Select if matches!(t, Type::Ptr { .. }) => {
                // The choice is between the pointers, not between their targets.
                let [a, b] =
                    [&args[1], &args[2]].map(|e| Expr::new(self.address(e), Prec::Additive));
                let e = self.compute(inst.op, 0, &[args[0].clone(), a, b], &types, t);
                self.held(e, result.expect("a choice has a type"))
            }
            Op::Make => self.make(result.expect("a made value has a type"), args),
            Op::Splat => match t {
                Type::Array { len, .. } => {
                    if len > MAX_ELEMENTS {
                        self.unsupported("a large array of equal elements");
                        return Expr::atom("0");
                    }
                    let parts: List<Expr> = (0..len).map(|_| args[0].clone()).collect();
                    self.make(result.expect("a filled value has a type"), &parts)
                }
                t => self.fill(t, &args[0]),
            },
            Op::Swizzle => {
                let s = Swizzle(inst.data);
                if let Type::Scalar(_) = types[0] {
                    return if s.len() == 1 {
                        args[0].clone()
                    } else {
                        self.fill(t, &args[0])
                    };
                }
                let base = args[0].primary();
                Expr::new(text!("{base}.{}", swizzle_text(s)), Prec::Postfix)
            }
            Op::PtrToInt => {
                let a = self.address(&args[0]);
                let number = self.shape_name(Type::Scalar(Scalar::U64));
                Expr::call(&number, &[a])
            }
            Op::IntToPtr | Op::PtrCast => {
                let ty = result.expect("a pointer has a type");
                let name = self.type_name(ty);
                let x = match inst.op {
                    Op::PtrCast => self.address(&args[0]),
                    _ if self.lang == Lang::Glsl => args[0].text.clone(),
                    _ => args[0].at(Prec::Prefix),
                };
                if self.lang == Lang::Glsl {
                    return self.held(Expr::call(&name, &[x]), ty);
                }
                self.held(Expr::new(text!("({name}){x}"), Prec::Prefix), ty)
            }
            Op::PtrOffset => {
                let a = self.address(&args[0]);
                if args[0].stored.is_bare {
                    return self.step_over_block(a, &args[1], types[1], types[0]);
                }
                let e = Expr::new(
                    text!("{a} + {}", args[1].at(Prec::Multiplicative)),
                    Prec::Additive,
                );
                self.held(e, result.expect("a pointer has a type"))
            }
            Op::NonUniform => match self.lang {
                Lang::Hlsl => {
                    let name = "NonUniformResourceIndex";
                    Expr::call(name, &[args[0].text.clone()])
                }
                Lang::Glsl => {
                    self.extension("GL_EXT_nonuniform_qualifier");
                    Expr::call("nonuniformEXT", &[args[0].text.clone()])
                }
                _ => args[0].clone(),
            },
            Op::Printf => self.print(args, &types),
            Op::Attribute
            | Op::IsHelper
            | Op::TargetSamples
            | Op::SamplePosition
            | Op::Clock
            | Op::UniformLoad => self.stage_value(inst, args, t),
            Op::SystemValue => {
                self.system_value(System::ALL[inst.data as usize % System::ALL.len()], t)
            }
            Op::ConstPtr
            | Op::BufPtr
            | Op::BufLen
            | Op::BufCount
            | Op::BufAppend
            | Op::BufConsume
            | Op::ByteLoad
            | Op::ByteStore
            | Op::BytePtr => self.buffer(i, args, &types, t),
            Op::TexSample
            | Op::TexGather
            | Op::TexLoad
            | Op::TexStore
            | Op::TexSize
            | Op::TexLevels
            | Op::TexSamples
            | Op::TexSamplePosition
            | Op::SubpassLoad
            | Op::TexFeedback
            | Op::TexLod
            | Op::TexAtomic => self.texture(i, args, &types, t),
            Op::ResourceAt if self.lang == Lang::Metal => {
                self.numbered_resource(&args[0], &types, t)
            }
            Op::ResourceAt => Expr::call("accelerationStructureEXT", &[args[0].arg(self.lang)]),
            Op::RayQuery | Op::RayQueryGet => self.ray_query(inst, args, t),
            Op::HitObject | Op::HitObjectGet | Op::ReorderThread => self.hit_object(inst, args, t),
            Op::TraceRay | Op::CallShader | Op::ReportHit | Op::EndHit | Op::RayGet => {
                self.ray_stage(inst, args, t)
            }
            Op::CoopMul | Op::CoopOuter | Op::CoopSum => self.matrix_in_memory(i, args, &types, t),
            Op::Atomic | Op::Barrier | Op::Wave => self.thread_op(i, args, &types, t),
            Op::NodeRecord
            | Op::NodeCount
            | Op::NodeElem
            | Op::NodeIsValid
            | Op::NodeAllocate
            | Op::NodeIncrement
            | Op::NodeComplete
            | Op::MemoryBarrier => self.node_op(i, args),
            op => self.compute(op, inst.data, args, &types, t),
        }
    }

    /// An instruction that is a function of its operands. Matrices are taken apart where the language lacks the operation.
    pub fn compute(
        &mut self,
        op: Op,
        data: u32,
        args: &[Expr],
        types: &[Type],
        result: Type,
    ) -> Expr {
        let Some(&first) = types.first() else {
            // Whatever computes something takes operands. The rest is for the passes to replace.
            self.unsupported(format_args!("the instruction {}", op.name()));
            return Expr::atom("0");
        };
        if let Type::Matrix { rows, .. } = first
            && is_elementwise(op)
            && !self.has_matrix_operator(op)
        {
            let row_types: List<Type> = types.iter().map(|&t| row(t)).collect();
            let mut parts: List<Text> = List::new();
            for k in 0..rows {
                let index = self.number(Scalar::I32, k as u64);
                let row_args: List<Expr> = args
                    .iter()
                    .zip(types)
                    .map(|(a, &t)| {
                        if is_matrix(t) {
                            a.index(&index.text)
                        } else {
                            a.clone()
                        }
                    })
                    .collect();
                let r = self.compute(op, data, &row_args, &row_types, row(result));
                parts.push(r.arg(self.lang));
            }
            let name = self.shape_name(result);
            return Expr::call(&name, &parts);
        }
        let vector = matches!(first, Type::Vector(..));
        let scalar = first.scalar().unwrap_or(Scalar::I32);
        let lang = self.lang;
        match op {
            Op::Cast => self.cast(&args[0], types[0], result),
            Op::BitCast => self.bitcast(&args[0], types[0], result),
            Op::Select => {
                let [c, a, b] = [&args[0], &args[1], &args[2]];
                match (lang, types[0]) {
                    _ if &*a.text == "true" => Expr::infix(lang, "||", Prec::Or, c, b),
                    _ if &*b.text == "false" => Expr::infix(lang, "&&", Prec::And, c, a),
                    // Since version 6.0 `?:` takes only scalars, and before it there is no `select`.
                    (Lang::Hlsl, _)
                        if !matches!(result, Type::Scalar(_)) && self.platform.allows((6, 0)) =>
                    {
                        Expr::call("select", &[c.text.clone(), a.text.clone(), b.text.clone()])
                    }
                    (Lang::Wgsl, _) | (Lang::Metal, Type::Vector(..)) => {
                        Expr::call("select", &[b.arg(lang), a.arg(lang), c.arg(lang)])
                    }
                    (Lang::Glsl, Type::Vector(..)) => {
                        Expr::call("mix", &[b.text.clone(), a.text.clone(), c.text.clone()])
                    }
                    _ => Expr::new(
                        text!(
                            "{} ? {} : {}",
                            c.at(Prec::Or),
                            a.at(Prec::Or),
                            b.at(Prec::Or)
                        ),
                        Prec::Conditional,
                    ),
                }
            }
            Op::Any | Op::All if matches!(first, Type::Scalar(_)) => args[0].clone(),
            Op::Any => Expr::call("any", &[args[0].arg(lang)]),
            Op::All => Expr::call("all", &[args[0].arg(lang)]),
            Op::Not if lang == Lang::Glsl && vector => Expr::call("not", &[args[0].text.clone()]),
            Op::Neg if lang == Lang::Wgsl && scalar.is_unsigned() => {
                let zero = self.number(scalar, 0);
                let zero = if vector {
                    self.fill(types[0], &zero)
                } else {
                    zero
                };
                Expr::infix(lang, "-", Prec::Additive, &zero, &args[0])
            }
            Op::Neg if is_matrix(types[0]) && matches!(lang, Lang::Metal | Lang::Wgsl) => {
                let minus = literal::float(lang, scalar, -1.0);
                Expr::infix(lang, "*", Prec::Multiplicative, &args[0], &minus)
            }
            Op::Neg | Op::Not | Op::BitNot => {
                let sign = match op {
                    Op::Neg => "-",
                    Op::Not => "!",
                    _ => "~",
                };
                let e = Expr::new(text!("{sign}{}", args[0].primary()), Prec::Prefix);
                self.narrow(e, op, types[0])
            }
            // The operators are only for scalars there, and before that version there are no functions for it.
            Op::And | Op::Or
                if lang == Lang::Hlsl
                    && !matches!(first, Type::Scalar(_))
                    && !self.platform.is_old_hlsl() =>
            {
                let f = if op == Op::And { "and" } else { "or" };
                Expr::call(f, &[args[0].text.clone(), args[1].text.clone()])
            }
            Op::And | Op::Or if vector && matches!(lang, Lang::Wgsl | Lang::Glsl) => {
                let (sign, prec) = if op == Op::And {
                    ("&", Prec::BitAnd)
                } else {
                    ("|", Prec::BitOr)
                };
                if lang == Lang::Wgsl {
                    return Expr::infix(lang, sign, prec, &args[0], &args[1]);
                }
                // GLSL has no logical operators on vectors.
                let n = types[0].width().unwrap_or(1);
                Expr::atom(text!(
                    "bvec{n}(uvec{n}({}) {sign} uvec{n}({}))",
                    args[0].text,
                    args[1].text
                ))
            }
            // `%` on floats has a defined result in HLSL only when both operands have the same sign.
            Op::Rem if scalar.is_float() && matches!(lang, Lang::Metal | Lang::Hlsl) => {
                if scalar == Scalar::F64 && lang == Lang::Hlsl {
                    self.absent("remainder of 'double'", crate::instead::ROUNDED);
                }
                Expr::call("fmod", &[args[0].arg(lang), args[1].arg(lang)])
            }
            Op::Rem if scalar.is_float() && lang == Lang::Glsl => {
                // `mod` takes the sign of the second operand.
                let [a, b] = [args[0].primary(), args[1].primary()];
                Expr::new(text!("{a} - {b} * trunc({a} / {b})"), Prec::Additive)
            }
            Op::Rem if scalar.is_signed() && lang == Lang::Glsl => {
                // `%` has no defined result there when an operand is negative.
                let [a, b] = [args[0].primary(), args[1].primary()];
                Expr::new(text!("{a} - {b} * ({a} / {b})"), Prec::Additive)
            }
            Op::Mul if is_matrix(types[0]) && lang == Lang::Glsl => Expr::call(
                "matrixCompMult",
                &[args[0].text.clone(), args[1].text.clone()],
            ),
            Op::Shl | Op::Shr => {
                let mut count = args[1].clone();
                if lang == Lang::Wgsl && scalar.is_signed() {
                    // The number of bits to shift is unsigned in WGSL.
                    let to = match types[1] {
                        Type::Vector(_, n) => Type::Vector(Scalar::U32, n),
                        _ => Type::Scalar(Scalar::U32),
                    };
                    count = self.cast(&count, types[1], to);
                }
                let name = self.shape_name(types[1]);
                let digits = count
                    .text
                    .strip_prefix(&*name)
                    .and_then(|t| t.strip_prefix('(')?.strip_suffix(')'))
                    .unwrap_or(&count.text);
                let fits = digits
                    .trim_end_matches(['U', 'L'])
                    .parse()
                    .is_ok_and(|n: u32| n < scalar.bits());
                let promoted = lang == Lang::Metal && !vector && scalar.bits() < 32;
                if (lang == Lang::Glsl || promoted) && !fits {
                    // A shift by the width or more has no defined result in GLSL.
                    // MSL counts modulo 32 for small integers, because it widens them first.
                    let mask = self.number(scalar, scalar.bits() as u64 - 1);
                    count = Expr::infix(lang, "&", Prec::BitAnd, &count, &mask);
                }
                let sign = if op == Op::Shl { "<<" } else { ">>" };
                let e = Expr::infix(lang, sign, Prec::Shift, &args[0], &count);
                self.narrow(e, op, types[0])
            }
            Op::Dot if vector && scalar.is_int() && matches!(lang, Lang::Metal | Lang::Glsl) => {
                let n = types[0].width().unwrap_or(1) as usize;
                let mut t = Text::new();
                for (k, l) in LETTERS[..n].iter().enumerate() {
                    let plus = if k > 0 { " + " } else { "" };
                    t.push_str(&text!(
                        "{plus}{}.{l} * {}.{l}",
                        args[0].primary(),
                        args[1].primary()
                    ));
                }
                self.narrow(Expr::new(t, Prec::Additive), op, result)
            }
            Op::IsNan | Op::IsInf | Op::IsFinite if lang == Lang::Wgsl => {
                self.float_class(op, &args[0], types[0])
            }
            Op::IsFinite if lang == Lang::Glsl => {
                let x = &args[0].text;
                if vector {
                    let n = types[0].width().unwrap_or(1);
                    Expr::atom(text!(
                        "not(bvec{n}(uvec{n}(isnan({x})) | uvec{n}(isinf({x}))))"
                    ))
                } else {
                    Expr::new(text!("!(isnan({x}) || isinf({x}))"), Prec::Prefix)
                }
            }
            Op::BitFieldExtract if lang == Lang::Hlsl && scalar.bits() == 16 => {
                // The kind of integer that a shift gives depends on both operands, so it is done with 32 bits.
                let to = if scalar.is_signed() {
                    Scalar::I32
                } else {
                    Scalar::U32
                };
                let wide = with_scalar(types[0], to);
                let mut args: List<Expr> = args.iter().cloned().collect();
                let mut types: List<Type> = types.iter().copied().collect();
                args[0] = self.cast(&args[0], types[0], wide);
                types[0] = wide;
                let e = self.compute(op, data, &args, &types, wide);
                self.cast(&e, wide, result)
            }
            Op::F32ToF16 | Op::F16ToF32 => self.half_bits(op, &args[0], types[0]),
            Op::Pack | Op::Unpack => {
                self.pack(op, Packing::from_bits(data), &args[0], types[0], result)
            }
            Op::BitFieldInsert if lang == Lang::Hlsl => {
                let texts: List<Text> = args.iter().map(|a| a.arg(lang)).collect();
                let f = self.helper("bitfield_insert", |name| {
                    text!(
                        "uint4 {name}(uint4 base, uint4 insert, uint offset, uint count)\n{{\n    \
                         uint mask = (count >= 32U ? 4294967295U : (1U << count) - 1U) << offset;\n    \
                         return (base & ~mask) | ((insert << offset) & mask);\n}}\n"
                    )
                });
                if scalar.bits() != 32 {
                    self.unsupported("bitfieldInsert on integers that do not have 32 bits in HLSL");
                }
                let name = self.shape_name(result);
                let part = match types[0] {
                    Type::Vector(_, n) => &"xyzw"[..n as usize],
                    _ => "x",
                };
                // One function serves all sizes: smaller operands are widened and the rest is dropped.
                let wide = |t: &Text| match types[0].width().unwrap_or(1) {
                    4 => text!("uint4({t})"),
                    1 => text!("(uint4){t}"),
                    n => text!("uint4({t}, (uint{})0U)", 4 - n),
                };
                let call = Expr::call(
                    &f,
                    &[
                        wide(&texts[0]),
                        wide(&texts[1]),
                        texts[2].clone(),
                        texts[3].clone(),
                    ],
                );
                Expr::call(&name, &[text!("{}.{part}", call.text)])
            }
            Op::Ddx | Op::Ddy | Op::Fwidth => {
                let Some((_, rows)) = DERIVATIVES.iter().find(|(o, _)| *o == op) else {
                    return args[0].clone();
                };
                let t = rows[data as usize % 3][self.slot()];
                if lang == Lang::Wgsl && types[0].scalar() == Some(Scalar::F16) {
                    // WGSL has them only for `f32`, which holds every `f16`.
                    let wide = with_scalar(types[0], Scalar::F32);
                    let x = self.cast(&args[0], types[0], wide);
                    let e = self.fill_template(t, &[x], &[wide], wide);
                    return self.cast(&e, wide, result);
                }
                self.fill_template(t, args, types, result)
            }
            op => {
                if let Some((sign, prec)) = operator(op) {
                    if lang == Lang::Glsl
                        && vector
                        && let Some(f) = glsl_comparison(op)
                    {
                        return Expr::call(f, &[args[0].text.clone(), args[1].text.clone()]);
                    }
                    // A vector and a scalar can be mixed, so a repeated scalar is written once.
                    let short = |e: &Expr| match &e.filled_with {
                        Some((t, p)) => Expr::new(t.clone(), *p),
                        None => e.clone(),
                    };
                    let both = args[0].filled_with.is_some() && args[1].filled_with.is_some();
                    let mixes = !both && !matches!(op, Op::And | Op::Or);
                    let [a, b] = if mixes {
                        [short(&args[0]), short(&args[1])]
                    } else {
                        [args[0].clone(), args[1].clone()]
                    };
                    let e = Expr::infix(lang, sign, prec, &a, &b);
                    return self.narrow(e, op, types[0]);
                }
                // Only the form with an exponent of integers has a version for doubles in GLSL, because the other one goes through `exp2`.
                let raises = lang == Lang::Glsl
                    && op == Op::Ldexp
                    && types[1].scalar().is_some_and(|s| s.is_float());
                if scalar == Scalar::F64 && (raises || !takes_double(lang, op)) {
                    // The compiler of HLSL would round the operand to a float and say nothing.
                    self.absent(
                        format_args!("'{}' for 'double'", op.name()),
                        crate::instead::ROUNDED,
                    );
                }
                if lang == Lang::Glsl
                    && scalar.bits() != 32
                    && matches!(
                        op,
                        Op::CountBits
                            | Op::ReverseBits
                            | Op::FirstBitHigh
                            | Op::FirstBitLow
                            | Op::BitFieldExtract
                            | Op::BitFieldInsert
                    )
                {
                    self.unsupported(format_args!(
                        "{} on integers that do not have 32 bits in GLSL",
                        op.name()
                    ));
                }
                match self.spelling(op, types) {
                    Some(t) if !t.is_empty() => {
                        let e = self.fill_template(t, args, types, result);
                        self.narrow(e, op, types[0])
                    }
                    _ => {
                        self.lacks_operation(op.name());
                        args[0].clone()
                    }
                }
            }
        }
    }

    /// MSL computes with small integers as `int`, so the result has to be cut back.
    ///
    /// Where the number is right anyway, the type is not, and functions like `clz` and `as_type` give another result for it.
    fn narrow(&mut self, e: Expr, op: Op, ty: Type) -> Expr {
        let small = matches!(ty, Type::Scalar(s) if s.is_int() && s.bits() < 32);
        let grows = matches!(
            op,
            Op::Neg
                | Op::BitNot
                | Op::Add
                | Op::Sub
                | Op::Mul
                | Op::Div
                | Op::Rem
                | Op::Shl
                | Op::Shr
                | Op::BitAnd
                | Op::BitOr
                | Op::BitXor
                | Op::Mad
                | Op::Dot
        );
        if self.lang == Lang::Metal && small && grows {
            let name = self.shape_name(ty);
            Expr::call(&name, &[e.text])
        } else {
            e
        }
    }

    pub fn cast(&mut self, e: &Expr, from: Type, to: Type) -> Expr {
        let same = from.scalar() == to.scalar()
            && (from.width() == to.width() && from.width().is_some() || is_matrix(from));
        if same {
            return e.clone();
        }
        let name = self.shape_name(to);
        let wide = from.scalar().is_some_and(|s| s.bits() == 64);
        if self.lang == Lang::Wgsl
            && to == Type::Scalar(Scalar::U32)
            && let Some(digits) = e
                .text
                .strip_prefix("i32(")
                .and_then(|t| t.strip_suffix(')'))
            && let Ok(n) = digits.parse::<u32>()
        {
            return self.number(Scalar::U32, n as u64);
        }
        if self.lang == Lang::Metal && matches!(to, Type::Vector(Scalar::Bool, _)) && wide {
            // The conversion looks only at half of the bits.
            let from = self.shape_name(from);
            return Expr::new(text!("{} != {from}(0)", e.at(Prec::Shift)), Prec::Equality);
        }
        if self.lang == Lang::Metal && is_matrix(from) {
            // MSL converts matrices only from the same number of bits, so the rows are converted.
            let Type::Matrix { rows, .. } = from else {
                return e.clone();
            };
            let part = self.shape_name(row(to));
            let parts: List<Text> = (0..rows)
                .map(|k| text!("{part}({}[{k}])", e.primary()))
                .collect();
            return Expr::call(&name, &parts);
        }
        Expr::call(&name, &[e.arg(self.lang)])
    }

    /// Gives the bits of a number or vector another type of the same size.
    fn bitcast(&mut self, e: &Expr, from: Type, to: Type) -> Expr {
        if from == to {
            return e.clone();
        }
        let (Some(a), Some(b)) = (from.scalar(), to.scalar()) else {
            return e.clone();
        };
        let lang = self.lang;
        let x = e.arg(lang);
        if matches!(lang, Lang::Metal | Lang::Wgsl) {
            let name = self.shape_name(to);
            let f = if lang == Lang::Metal {
                "as_type"
            } else {
                "bitcast"
            };
            return Expr::atom(text!("{f}<{name}>({x})"));
        }
        if a.bits() == b.bits() {
            return self.bitcast_each(e, from, to);
        }
        let halves = Type::Vector(Scalar::U32, 2);
        let f = match (lang, from, to) {
            (Lang::Glsl, _, Type::Scalar(Scalar::F64)) if from == halves => "packDouble2x32",
            (Lang::Glsl, _, Type::Scalar(Scalar::U64)) if from == halves => "packUint2x32",
            (Lang::Glsl, Type::Scalar(Scalar::F64), _) if to == halves => "unpackDouble2x32",
            (Lang::Glsl, Type::Scalar(Scalar::U64), _) if to == halves => "unpackUint2x32",
            _ => "",
        };
        if !f.is_empty() {
            return Expr::call(f, &[x]);
        }
        if lang == Lang::Hlsl
            && matches!(
                (a, b),
                (Scalar::U32, Scalar::F64) | (Scalar::F64, Scalar::U32)
            )
        {
            return self.halves_of_doubles(e, from, to);
        }
        // Unsigned integers are joined or split by shifts. The rest is a conversion between types of one size.
        let part = |k: u32| match from {
            Type::Vector(..) => e.member(lang, LETTERS[k as usize]),
            _ => e.clone(),
        };
        let (small, large) = (a.bits().min(b.bits()), a.bits().max(b.bits()));
        let (narrow, wide) = (a.unsigned(), b.unsigned());
        let name = self.shape_name(Type::Scalar(wide));
        let mut parts: List<Expr> = List::new();
        for k in 0..to.width().unwrap_or(1) {
            let mut all: Option<Expr> = None;
            let (first, n) = if a.bits() < b.bits() {
                (k * (large / small), large / small)
            } else {
                (k / (large / small), 1)
            };
            for j in 0..n {
                let bits =
                    self.bitcast_each(&part(first + j), Type::Scalar(a), Type::Scalar(narrow));
                let shift = |sign, e: &Expr, by: u32| match by {
                    0 => e.clone(),
                    n => {
                        let n = literal::scalar(lang, Scalar::U32, n as u64);
                        Expr::infix(lang, sign, Prec::Shift, e, &n)
                    }
                };
                let bits = if n == 1 {
                    let bits = shift(">>", &bits, k % (large / small) * small);
                    Expr::call(&name, &[bits.text])
                } else {
                    shift("<<", &Expr::call(&name, &[bits.text]), j * small)
                };
                all = Some(match all {
                    Some(all) => Expr::infix(lang, "|", Prec::BitOr, &all, &bits),
                    None => bits,
                });
            }
            let all = all.expect("a component has bits");
            parts.push(self.bitcast_each(&all, Type::Scalar(wide), Type::Scalar(b)));
        }
        if let [one] = &parts[..] {
            return one.clone();
        }
        let name = self.shape_name(to);
        let parts: List<Text> = parts.into_iter().map(|p| p.text).collect();
        Expr::call(&name, &parts)
    }

    /// The same for types whose components have the same size, in HLSL and GLSL.
    fn bitcast_each(&mut self, e: &Expr, from: Type, to: Type) -> Expr {
        let (Some(a), Some(b)) = (from.scalar(), to.scalar()) else {
            return e.clone();
        };
        if a == b {
            return e.clone();
        }
        let name = self.shape_name(to);
        let lang = self.lang;
        let x = e.arg(lang);
        if a.is_int() && b.is_int() {
            return Expr::call(&name, &[x]);
        }
        let f = match (lang, a, b) {
            (Lang::Hlsl, _, Scalar::F32) => "asfloat",
            (Lang::Hlsl, _, Scalar::I32) => "asint",
            (Lang::Hlsl, _, Scalar::U32) => "asuint",
            (Lang::Hlsl, _, Scalar::F16) => "asfloat16",
            (Lang::Hlsl, _, Scalar::I16) => "asint16",
            (Lang::Hlsl, _, Scalar::U16) => "asuint16",
            (Lang::Hlsl, ..) => return self.bitcast_double(e, from, to),
            (_, Scalar::F32, Scalar::I32) => "floatBitsToInt",
            (_, Scalar::F32, _) => "floatBitsToUint",
            (_, Scalar::I32, _) => "intBitsToFloat",
            (_, Scalar::U32, _) => "uintBitsToFloat",
            (_, Scalar::F16, Scalar::I16) => "float16BitsToInt16",
            (_, Scalar::F16, _) => "float16BitsToUint16",
            (_, Scalar::I16, _) => "int16BitsToFloat16",
            (_, Scalar::U16, _) => "uint16BitsToFloat16",
            (_, Scalar::F64, Scalar::I64) => "doubleBitsToInt64",
            (_, Scalar::F64, _) => "doubleBitsToUint64",
            (_, Scalar::I64, _) => "int64BitsToDouble",
            _ => "uint64BitsToDouble",
        };
        Expr::call(f, &[x])
    }

    /// Makes doubles from the halves of their bits in HLSL, or takes them apart.
    fn halves_of_doubles(&mut self, e: &Expr, from: Type, to: Type) -> Expr {
        let lang = self.lang;
        let part = |k: usize| match from {
            Type::Vector(..) => e.member(lang, LETTERS[k]).text,
            _ => e.text.clone(),
        };
        let mut parts: List<Text> = List::new();
        if to.scalar() == Some(Scalar::F64) {
            for k in 0..to.width().unwrap_or(1) as usize {
                parts.push(Expr::call("asdouble", &[part(2 * k), part(2 * k + 1)]).text);
            }
        } else {
            let split = self.helper("split_double", |name| {
                text!(
                    "uint2 {name}(double x)\n{{\n    uint low;\n    uint high;\n    asuint(x, low, high);\n    return uint2(low, high);\n}}\n"
                )
            });
            for k in 0..from.width().unwrap_or(1) as usize {
                parts.push(Expr::call(&split, &[part(k)]).text);
            }
        }
        match &parts[..] {
            [one] => Expr::atom(one.clone()),
            _ => {
                let name = self.shape_name(to);
                Expr::call(&name, &parts)
            }
        }
    }
    /// HLSL gives the bits of a `double` only as two halves, and only for one number at a time.
    fn bitcast_double(&mut self, e: &Expr, from: Type, to: Type) -> Expr {
        let f = if from.scalar() == Some(Scalar::F64) {
            self.helper("wide_bits", |name| {
                text!(
                    "uint64_t {name}(double x)\n{{\n    uint low;\n    uint high;\n    asuint(x, low, high);\n    return uint64_t(low) | (uint64_t(high) << 32U);\n}}\n"
                )
            })
        } else {
            self.helper("wide_double", |name| {
                text!(
                    "double {name}(uint64_t x)\n{{\n    return asdouble(uint(x), uint(x >> 32U));\n}}\n"
                )
            })
        };
        let one = |e: &Expr| Expr::call(&f, core::slice::from_ref(&e.text));
        let Type::Vector(_, n) = from else {
            let bits = one(e);
            return match to.scalar() {
                Some(Scalar::I64) => self.cast(&bits, Type::Scalar(Scalar::U64), to),
                _ => bits,
            };
        };
        let parts: List<Text> = LETTERS[..n as usize]
            .iter()
            .map(|c| one(&e.member(self.lang, c)).text)
            .collect();
        let name = self.shape_name(to);
        Expr::call(&name, &parts)
    }

    /// Tests the bits of a float.
    fn float_class(&mut self, op: Op, x: &Expr, ty: Type) -> Expr {
        let lang = self.lang;
        let n = ty.width().unwrap_or(1);
        let wide = if ty.scalar() == Some(Scalar::F16) {
            // Widening keeps infinities and NaN what they are.
            let f = vector_name(lang, Scalar::F32, n);
            Expr::call(&f, &[x.arg(lang)])
        } else {
            x.clone()
        };
        let u = vector_name(lang, Scalar::U32, n);
        let number = |bits: u32| match n {
            1 => text!("u32({bits})"),
            _ => text!("{u}(u32({bits}))"),
        };
        let sign = match op {
            Op::IsNan => ">",
            Op::IsInf => "==",
            _ => "<",
        };
        let t = text!(
            "(bitcast<{u}>({}) & {}) {sign} {}",
            wide.arg(lang),
            number(0x7fff_ffff),
            number(0x7f80_0000)
        );
        Expr::new(t, Prec::Relational)
    }

    /// Conversions between a float and the bits of a 16-bit float in an integer.
    fn half_bits(&mut self, op: Op, x: &Expr, ty: Type) -> Expr {
        let n = ty.width().unwrap_or(1);
        let lang = self.lang;
        let pack = op == Op::F32ToF16;
        let a = x.arg(lang);
        match lang {
            Lang::Metal => {
                let v = |s| vector_name(lang, s, n);
                let (h, us) = (v(Scalar::F16), v(Scalar::U16));
                Expr::atom(if pack {
                    text!("{}(as_type<{us}>({h}({a})))", v(Scalar::U32))
                } else {
                    text!("{}(as_type<{h}>({us}({a})))", v(Scalar::F32))
                })
            }
            Lang::Hlsl => Expr::call(if pack { "f32tof16" } else { "f16tof32" }, &[a]),
            _ => {
                let one = |c: &str| match (lang, pack) {
                    (Lang::Wgsl, true) => text!("pack2x16float(vec2<f32>({c}, 0.0f))"),
                    (Lang::Wgsl, false) => text!("unpack2x16float({c}).x"),
                    (_, true) => text!("packHalf2x16(vec2({c}, 0.0))"),
                    (_, false) => text!("unpackHalf2x16({c}).x"),
                };
                if n == 1 {
                    return Expr::atom(one(&a));
                }
                let parts: List<Text> = LETTERS[..n as usize]
                    .iter()
                    .map(|l| one(&text!("{}.{l}", x.primary())))
                    .collect();
                let to = if pack { Scalar::U32 } else { Scalar::F32 };
                Expr::call(&vector_name(lang, to, n), &parts)
            }
        }
    }

    /// Several small numbers in one integer.
    fn pack(&mut self, op: Op, p: Packing, x: &Expr, from: Type, result: Type) -> Expr {
        let lang = self.lang;
        let packs = op == Op::Pack;
        let mut a = x.arg(lang);
        let is = |s: Scalar| from.scalar() == Some(s);
        if lang == Lang::Wgsl && packs {
            // The functions take only their own kind of integer.
            a = match p {
                Packing::ClampU8 if is(Scalar::I32) => {
                    text!("vec4<u32>(max({a}, vec4<i32>(i32(0))))")
                }
                Packing::Uint4x8 if !is(Scalar::U32) => text!("vec4<u32>({a})"),
                Packing::Int4x8 | Packing::ClampS8 if !is(Scalar::I32) => text!("vec4<i32>({a})"),
                _ => a,
            };
        }
        if lang == Lang::Hlsl {
            return self.pack_hlsl(packs, p, x, result);
        }
        if lang == Lang::Glsl
            && !matches!(
                p,
                Packing::Unorm4x8
                    | Packing::Snorm4x8
                    | Packing::Unorm2x16
                    | Packing::Snorm2x16
                    | Packing::Half2x16
            )
        {
            self.extension("GL_EXT_shader_explicit_arithmetic_types_int8");
        }
        let to = self.shape_name(result);
        let t = match (lang, packs, p) {
            (Lang::Metal, true, Packing::Unorm4x8) => text!("pack_float_to_unorm4x8({a})"),
            (Lang::Metal, true, Packing::Snorm4x8) => text!("pack_float_to_snorm4x8({a})"),
            (Lang::Metal, true, Packing::Unorm2x16) => text!("pack_float_to_unorm2x16({a})"),
            (Lang::Metal, true, Packing::Snorm2x16) => text!("pack_float_to_snorm2x16({a})"),
            (Lang::Metal, true, Packing::Half2x16) => text!("as_type<uint>(half2({a}))"),
            (Lang::Metal, true, Packing::Uint4x8) => text!("as_type<uint>(uchar4({a}))"),
            (Lang::Metal, true, Packing::Int4x8) => text!("as_type<uint>(char4({a}))"),
            (Lang::Metal, true, Packing::ClampU8) => {
                text!("as_type<uint>(uchar4(clamp({a}, 0, 255)))")
            }
            (Lang::Metal, true, Packing::ClampS8) => {
                text!("as_type<uint>(char4(clamp({a}, -128, 127)))")
            }
            (Lang::Metal, false, Packing::Unorm4x8) => text!("unpack_unorm4x8_to_float({a})"),
            (Lang::Metal, false, Packing::Snorm4x8) => text!("unpack_snorm4x8_to_float({a})"),
            (Lang::Metal, false, Packing::Unorm2x16) => text!("unpack_unorm2x16_to_float({a})"),
            (Lang::Metal, false, Packing::Snorm2x16) => text!("unpack_snorm2x16_to_float({a})"),
            (Lang::Metal, false, Packing::Half2x16) => text!("float2(as_type<half2>({a}))"),
            (Lang::Metal, false, Packing::Uint4x8 | Packing::ClampU8) => {
                text!("{to}(as_type<uchar4>({a}))")
            }
            (Lang::Metal, false, _) => text!("{to}(as_type<char4>({a}))"),
            (Lang::Wgsl, true, Packing::Unorm4x8) => text!("pack4x8unorm({a})"),
            (Lang::Wgsl, true, Packing::Snorm4x8) => text!("pack4x8snorm({a})"),
            (Lang::Wgsl, true, Packing::Unorm2x16) => text!("pack2x16unorm({a})"),
            (Lang::Wgsl, true, Packing::Snorm2x16) => text!("pack2x16snorm({a})"),
            (Lang::Wgsl, true, Packing::Half2x16) => text!("pack2x16float({a})"),
            (Lang::Wgsl, true, Packing::Uint4x8) => text!("pack4xU8({a})"),
            (Lang::Wgsl, true, Packing::Int4x8) => text!("pack4xI8({a})"),
            (Lang::Wgsl, true, Packing::ClampU8) => text!("pack4xU8Clamp({a})"),
            (Lang::Wgsl, true, Packing::ClampS8) => text!("pack4xI8Clamp({a})"),
            (Lang::Wgsl, false, Packing::Unorm4x8) => text!("unpack4x8unorm({a})"),
            (Lang::Wgsl, false, Packing::Snorm4x8) => text!("unpack4x8snorm({a})"),
            (Lang::Wgsl, false, Packing::Unorm2x16) => text!("unpack2x16unorm({a})"),
            (Lang::Wgsl, false, Packing::Snorm2x16) => text!("unpack2x16snorm({a})"),
            (Lang::Wgsl, false, Packing::Half2x16) => text!("unpack2x16float({a})"),
            (Lang::Wgsl, false, Packing::Uint4x8 | Packing::ClampU8) => text!("unpack4xU8({a})"),
            (Lang::Wgsl, false, _) => text!("unpack4xI8({a})"),
            (_, true, Packing::Unorm4x8) => text!("packUnorm4x8({a})"),
            (_, true, Packing::Snorm4x8) => text!("packSnorm4x8({a})"),
            (_, true, Packing::Unorm2x16) => text!("packUnorm2x16({a})"),
            (_, true, Packing::Snorm2x16) => text!("packSnorm2x16({a})"),
            (_, true, Packing::Half2x16) => text!("packHalf2x16({a})"),
            (_, true, Packing::Uint4x8) => text!("pack32(u8vec4({a}))"),
            (_, true, Packing::Int4x8) => text!("uint(pack32(i8vec4({a})))"),
            (_, true, Packing::ClampU8) => text!("pack32(u8vec4(clamp({a}, 0, 255)))"),
            (_, true, Packing::ClampS8) => text!("uint(pack32(i8vec4(clamp({a}, -128, 127))))"),
            (_, false, Packing::Unorm4x8) => text!("unpackUnorm4x8({a})"),
            (_, false, Packing::Snorm4x8) => text!("unpackSnorm4x8({a})"),
            (_, false, Packing::Unorm2x16) => text!("unpackUnorm2x16({a})"),
            (_, false, Packing::Snorm2x16) => text!("unpackSnorm2x16({a})"),
            (_, false, Packing::Half2x16) => text!("unpackHalf2x16({a})"),
            (_, false, Packing::Uint4x8 | Packing::ClampU8) => text!("{to}(unpack8({a}))"),
            (_, false, _) => text!("{to}(unpack8(int({a})))"),
        };
        // The signed and unsigned forms give either kind of integer, whatever the source asked for.
        if packs || lang != Lang::Wgsl || result.is_float() {
            return Expr::atom(t);
        }
        Expr::call(&to, &[t])
    }

    /// HLSL has these functions only in new versions, so they are computed.
    fn pack_hlsl(&mut self, packs: bool, p: Packing, x: &Expr, result: Type) -> Expr {
        let (n, bits) = match p {
            Packing::Unorm2x16 | Packing::Snorm2x16 | Packing::Half2x16 => (2u32, 16u32),
            _ => (4, 8),
        };
        let mask = (1u32 << bits) - 1;
        let top = if matches!(p, Packing::Snorm4x8 | Packing::Snorm2x16) {
            mask >> 1
        } else {
            mask
        };
        let a = x.arg(self.lang);
        let signed = matches!(p, Packing::Int4x8 | Packing::ClampS8);
        if packs {
            let combine = self.helper(if n == 2 { "pack2" } else { "pack4" }, |name| {
                let mut t = text!("uint {name}(uint{n} x)\n{{\n    x &= {mask}U;\n    return x.x");
                for k in 1..n {
                    t.push_str(&text!(" | (x.{} << {}U)", LETTERS[k as usize], k * bits));
                }
                t.push_str(";\n}\n");
                t
            });
            let parts = match p {
                Packing::Unorm4x8 | Packing::Unorm2x16 => {
                    text!("uint{n}(round(saturate({a}) * {top}.0f))")
                }
                Packing::Snorm4x8 | Packing::Snorm2x16 => {
                    text!("uint{n}(int{n}(round(clamp({a}, -1.0f, 1.0f) * {top}.0f)))")
                }
                Packing::Half2x16 => text!("f32tof16({a})"),
                Packing::ClampU8 => text!("uint4(clamp({a}, 0, 255))"),
                Packing::ClampS8 => text!("uint4(clamp({a}, -128, 127))"),
                _ => text!("uint4({a})"),
            };
            return Expr::call(&combine, &[parts]);
        }
        // Shifting to the top and back copies the sign.
        let is_signed = signed || matches!(p, Packing::Snorm4x8 | Packing::Snorm2x16);
        let split = self.helper(
            match (n, is_signed) {
                (2, false) => "unpack2",
                (2, true) => "unpack2_signed",
                (_, false) => "unpack4",
                (_, true) => "unpack4_signed",
            },
            |name| {
                let ty = if is_signed { "int" } else { "uint" };
                let mut shifts = Text::new();
                for k in 0..n {
                    let comma = if k > 0 { ", " } else { "" };
                    shifts.push_str(&text!("{comma}{}U", 32 - bits * (k + 1)));
                }
                text!(
                    "{ty}{n} {name}(uint x)\n{{\n    return {ty}{n}(((uint{n})x) << uint{n}({shifts})) >> {}U;\n}}\n",
                    32 - bits
                )
            },
        );
        let parts = Expr::call(&split, &[a]).text;
        let to = self.shape_name(result);
        match p {
            Packing::Unorm4x8 | Packing::Unorm2x16 => {
                Expr::new(text!("float{n}({parts}) / {top}.0f"), Prec::Multiplicative)
            }
            Packing::Snorm4x8 | Packing::Snorm2x16 => {
                Expr::atom(text!("max(float{n}({parts}) / {top}.0f, -1.0f)"))
            }
            Packing::Half2x16 => Expr::atom(text!("f16tof32({parts})")),
            _ => Expr::atom(text!("{to}({parts})")),
        }
    }

    /// Instructions with two results.
    pub fn pair(&mut self, i: InstId, args: &[Expr]) {
        let body = self.body();
        let inst = &body.insts[i];
        let [first, second] = [inst.results.at(0), inst.results.at(1)];
        let lang = self.lang;
        let x = args[0].arg(lang);
        let ty = self.val_type(body, body.args(i)[0]);
        let used = |e: &Self, v| e.frame.plan.uses[v] > 0;
        if lang == Lang::Hlsl && ty.scalar() == Some(Scalar::F64) {
            self.absent(
                format_args!("'{}' for 'double'", inst.op.name()),
                crate::instead::ROUNDED,
            );
        }
        if inst.op == Op::MulWide {
            let y = args[1].arg(lang);
            let low = Expr::infix(lang, "*", Prec::Multiplicative, &args[0], &args[1]);
            let signed = ty.scalar().is_some_and(Scalar::is_signed);
            if ty.scalar().is_some_and(|s| s.bits() != 32) {
                self.unsupported("the wide product of integers that do not have 32 bits");
            }
            if used(self, first) {
                self.name_value(first, low, false);
            }
            if !used(self, second) {
                return;
            }
            let name = self.shape_name(ty);
            let n = ty.width().unwrap_or(1);
            let high = match lang {
                Lang::Metal => Expr::call("mulhi", &[x, y]),
                Lang::Hlsl => {
                    let wide = if signed { Scalar::I64 } else { Scalar::U64 };
                    let wide = vector_name(lang, wide, n);
                    Expr::atom(text!("{name}(({wide}({x}) * {wide}({y})) >> 32)"))
                }
                Lang::Glsl => {
                    let h = self.declare_result_of(second);
                    let unused = self.namer.temp();
                    let d = self.declare(body.values[second], &unused, Stored::default());
                    self.put(text!("{d};"));
                    let f = if signed {
                        "imulExtended"
                    } else {
                        "umulExtended"
                    };
                    self.put(text!("{f}({x}, {y}, {h}, {unused});"));
                    return;
                }
                _ => {
                    // The high half from products of 16-bit halves. A negative factor counts 2^32 too much.
                    let v = vector_name(lang, Scalar::U32, 4);
                    let f = self.helper("mul_high", |name| {
                        text!(
                            "fn {name}(a : {v}, b : {v}) -> {v}\n{{\n    \
                             let low = {v}(u32(65535));\n    let half = {v}(u32(16));\n    \
                             let cross = (a >> half) * (b & low);\n    \
                             let middle = (a & low) * (b >> half) + (cross & low) + (((a & low) * (b & low)) >> half);\n    \
                             return (a >> half) * (b >> half) + (cross >> half) + (middle >> half);\n}}\n"
                        )
                    });
                    let part = &"xyzw"[..n as usize];
                    let wide = |t: &Text| match n {
                        1 => text!("{v}(u32({t}))"),
                        2 => text!("{v}(vec2<u32>({t}), vec2<u32>())"),
                        3 => text!("{v}(vec3<u32>({t}), u32(0))"),
                        _ => text!("{v}({t})"),
                    };
                    let high = text!("{name}({f}({}, {}).{part})", wide(&x), wide(&y));
                    if signed {
                        let shift = match n {
                            1 => text!("u32(31)"),
                            n => text!("vec{n}<u32>(u32(31))"),
                        };
                        Expr::new(
                            text!("{high} - (({x} >> {shift}) & {y}) - (({y} >> {shift}) & {x})"),
                            Prec::Additive,
                        )
                    } else {
                        Expr::atom(high)
                    }
                }
            };
            self.name_value(second, high, false);
            return;
        }
        let f = inst.op.name();
        if lang == Lang::Wgsl {
            let both = self.namer.temp();
            let whole = if inst.op == Op::Modf { "whole" } else { "exp" };
            self.put(text!("let {both} = {f}({x});"));
            let e = Expr::new(text!("{both}.fract"), Prec::Postfix);
            self.frame.values.insert(first, e);
            let mut e = Expr::new(text!("{both}.{whole}"), Prec::Postfix);
            let to = self.m.ty(body.values[second]);
            if inst.op == Op::Frexp && ty.scalar() == Some(Scalar::F16) {
                // By the specification this is an `i32`, but some compilers give it 16 bits.
                e = Expr::atom(text!("{}({})", self.shape_name(to), e.text));
            }
            self.frame.values.insert(second, e);
            return;
        }
        // The function gives one result and writes the other into a variable.
        if lang == Lang::Hlsl && inst.op == Op::Frexp {
            let e = self.namer.temp();
            let d = self.declare(body.values[first], &e, Stored::default());
            self.put(text!("{d};"));
            self.frame.plan.uses[first] += 1;
            self.name_value(first, Expr::atom(text!("{f}({x}, {e})")), false);
            let to = self.shape_name(self.m.ty(body.values[second]));
            self.frame
                .values
                .insert(second, Expr::atom(text!("{to}({e})")));
            return;
        }
        let whole = self.declare_result_of(second);
        self.name_value(first, Expr::atom(text!("{f}({x}, {whole})")), false);
    }

    /// Writes an operation from its template.
    fn fill_template(&mut self, t: &str, args: &[Expr], types: &[Type], result: Type) -> Expr {
        let lang = self.lang;
        if !t.contains('$') {
            let texts: List<Text> = args.iter().map(|a| a.arg(lang)).collect();
            return Expr::call(t, &texts);
        }
        let scalar = types[0].scalar().unwrap_or(Scalar::F32);
        let mut out = Text::new();
        let mut rest = t;
        while let Some(at) = rest.find(['$', '#']) {
            out.push_str(&rest[..at]);
            if rest[at..].starts_with('#') {
                let body = &rest[at + 1..];
                let end = body.find('#').unwrap_or(0);
                let n = match &body[..end] {
                    "w" => literal::scalar(lang, scalar, scalar.bits() as u64 - 1),
                    "n" => literal::scalar(lang, Scalar::I32, scalar.bits() as u64 - 1),
                    "W" => literal::scalar(lang, Scalar::U32, scalar.bits() as u64),
                    n if scalar.is_float() => {
                        // Rounded to the type first, as the compiler would do with the number in the source.
                        let bits = scalar.float_bits(n.parse().unwrap_or(0.0));
                        literal::scalar(lang, scalar, bits)
                    }
                    n => literal::scalar(lang, scalar, n.parse().unwrap_or(0)),
                };
                out.push_str(&n.text);
                rest = &body[end + 1..];
                continue;
            }
            let name = &rest[at + 1..at + 2];
            rest = &rest[at + 2..];
            match name {
                "T" => out.push_str(&self.shape_name(result)),
                "A" => out.push_str(&self.shape_name(types[0])),
                "I" => out.push_str(&self.shape_name(with_scalar(types[0], Scalar::I32))),
                "D" => out.push_str(&self.shape_name(with_scalar(types[0], Scalar::F64))),
                k => {
                    let e = &args[k.parse::<usize>().unwrap_or(0).min(args.len() - 1)];
                    let alone =
                        (out.ends_with('(') || out.ends_with(", ")) && rest.starts_with([')', ',']);
                    out.push_str(&if alone {
                        e.arg(lang)
                    } else if out.ends_with('-') {
                        // Two signs in a row would be another operator.
                        e.primary()
                    } else {
                        e.at(Prec::Prefix)
                    });
                }
            }
        }
        out.push_str(rest);
        Expr::new(out, loosest(t))
    }

    /// A constant with a declaration, for uses that need a variable. The name is the same for all uses.
    pub fn named_constant(&mut self, c: ConstId) -> Text {
        if let Some(name) = self.constants.get(&c) {
            return name.clone();
        }
        let m = self.m;
        let (Const::Composite(t, _) | Const::Zero(t) | Const::Undef(t)) = m.consts.get(c) else {
            return self.constant(c).text;
        };
        if self.extents[*t].has_matrix {
            let call = self.matrix_constant(c, *t);
            self.constants.insert(c, call.clone());
            return call;
        }
        let init = self.constant(c);
        let init = Expr::atom(self.as_value(&init, *t));
        let name = self.namer.temp();
        self.declare_constant(c, *t, &name, &init);
        self.constants.insert(c, name.clone());
        name
    }
    pub fn declare_constant(&mut self, c: ConstId, t: TypeId, name: &str, init: &Expr) {
        let d = self.declare(t, name, Stored::new(Abi::Value));
        let word = match self.lang {
            Lang::Metal => "constant",
            Lang::Hlsl => "static const",
            // The compilers refuse the word before a type with an address.
            Lang::Glsl if self.extents[t].has_address || self.has_many_zeros(c) => "",
            _ => "const",
        };
        let gap = if word.is_empty() { "" } else { " " };
        self.decls
            .push_str(&text!("{word}{gap}{d} = {};\n\n", init.text));
    }

    /// A function that the output needs once. `write` gets the name and gives the declaration.
    pub fn helper(&mut self, key: &'static str, write: impl FnOnce(&str) -> Text) -> Text {
        if let Some(name) = self.helpers.get(key) {
            return name.clone();
        }
        let name = self.namer.fresh(key);
        let text = write(&name);
        self.decls.push_str(&text);
        self.decls.push('\n');
        self.helpers.insert(key, name.clone());
        name
    }
}

/// How tightly the outermost operator of a template binds.
fn loosest(t: &str) -> Prec {
    let mut depth = 0;
    let mut prec = Prec::Atom;
    for word in t.split_inclusive(' ') {
        let word_depth = depth;
        for c in word.chars() {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
        }
        if word_depth != 0 {
            continue;
        }
        let p = match word.trim_end() {
            "?" => Prec::Conditional,
            "+" | "-" => Prec::Additive,
            "*" | "/" => Prec::Multiplicative,
            _ => continue,
        };
        prec = prec.min(p);
    }
    prec
}
