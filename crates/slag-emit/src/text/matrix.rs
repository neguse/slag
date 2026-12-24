//! Cooperative matrices, which the threads of a wave or a group have together, for HLSL and MSL.
//!
//! HLSL has a header with a type for them from shader model 6.10 on, and MSL has matrices of eight rows and columns.

use super::coop::kind_of;
use super::expr::{Expr, Prec};
use super::memory::Stored;
use super::{Abi, Emitter};
use slag_base::{List, Text, text};
use slag_ir::*;

/// The methods and functions change a matrix, but every value here comes from an expression.
const MULTIPLY_ADD: &str = "\
template<typename A, typename B, typename C>
C NAME(A a, B b, C c)
{
    c.MultiplyAccumulate(a, b);
    return c;
}
";
const METAL_MULTIPLY_ADD: &str = "\
template<typename M>
M NAME(M a, M b, M c)
{
    M r;
    simdgroup_multiply_accumulate(r, a, b, c);
    return r;
}
";
const METAL_LOAD: &str = "\
template<typename M, typename P>
M NAME(P place, ulong stride, bool is_transposed)
{
    M r;
    simdgroup_load(r, place, stride, ulong2(0), is_transposed);
    return r;
}
";

/// What a matrix is for, as the header of HLSL names it.
fn usage_name(usage: MatrixUse) -> &'static str {
    match usage {
        MatrixUse::Left => "dx::linalg::MatrixUse::A",
        MatrixUse::Right => "dx::linalg::MatrixUse::B",
        MatrixUse::Sum => "dx::linalg::MatrixUse::Accumulator",
    }
}

impl Emitter<'_> {
    /// The name of the type of a cooperative matrix.
    pub fn matrix_type_name(&mut self, t: Type) -> Text {
        let Type::CoopMat {
            scalar,
            rows,
            cols,
            usage,
            scope,
        } = t
        else {
            return Text::new();
        };
        if self.lang == Lang::Metal {
            self.head("#include <metal_simdgroup_matrix>");
            let scalar = super::types::scalar_name(self.lang, scalar);
            return text!("simdgroup_matrix<{scalar}, {cols}, {rows}>");
        }
        self.head("#include <dx/linalg.h>");
        let kind = self.component(kind_of(scalar).map(|k| k as u64), true);
        let usage = usage_name(usage);
        let scope = match scope {
            Scope::Workgroup => "ThreadGroup",
            _ => "Wave",
        };
        text!(
            "dx::linalg::Matrix<{kind}, {rows}, {cols}, {usage}, dx::linalg::MatrixScope::{scope}>"
        )
    }
    /// A matrix with the same number everywhere.
    pub fn filled_matrix(&mut self, t: Type, x: &Expr) -> Expr {
        let name = self.matrix_type_name(t);
        let x = x.arg(self.lang);
        if self.lang != Lang::Metal {
            return Expr::atom(text!("{name}::Splat({x})"));
        }
        // The first two arguments of the function are those of the type.
        let shape = name.trim_start_matches("simdgroup_matrix");
        Expr::atom(text!("make_filled_simdgroup_matrix{shape}({x})"))
    }
    /// The call of a function that gives a struct or an array with such matrices in it.
    ///
    /// Compilers of both languages have no constants with a matrix, because only a function makes one.
    pub fn matrix_constant(&mut self, c: ConstId, t: TypeId) -> Text {
        let value = self.constant(c);
        let name = self.namer.fresh("matrices");
        let result = self.type_name(t);
        let x = self.declare(t, "x", Stored::new(Abi::Value));
        let init = value.text;
        self.decls.push_str(&text!(
            "{result} {name}()\n{{\n    {x} = {init};\n    return x;\n}}\n\n"
        ));
        text!("{name}()")
    }
    /// Instructions on cooperative matrices.
    pub fn matrix(&mut self, i: InstId, args: &[Expr], types: &[Type], t: Type) -> Expr {
        let body = self.body();
        let inst = &body.insts[i];
        let texts: List<Text> = args.iter().map(|a| a.arg(self.lang)).collect();
        let is_metal = self.lang == Lang::Metal;
        match inst.op {
            Op::Elem => Expr::atom(text!("{}.Get({})", args[0].primary(), texts[1])),
            Op::CoopMatLength => Expr::atom(text!("{}.Length()", args[0].primary())),
            Op::Cast => {
                let Type::CoopMat { scalar, usage, .. } = t else {
                    return args[0].clone();
                };
                let kind = self.component(kind_of(scalar).map(|k| k as u64), true);
                let usage = usage_name(usage);
                Expr::atom(text!("{}.Cast<{kind}, {usage}>()", args[0].primary()))
            }
            Op::CoopMatMulAdd => {
                if is_metal {
                    let name = self.template("__slang_simdgroup_mul_add", METAL_MULTIPLY_ADD);
                    return Expr::call(name, &texts);
                }
                if inst.data != 0 {
                    self.unsupported("a product of cooperative matrices that keeps the sum in the range of its numbers in HLSL");
                }
                let name = self.template("__slang_linalg_MatrixMulAdd", MULTIPLY_ADD);
                Expr::call(name, &texts)
            }
            Op::CoopMatLoad if is_metal => {
                let name = self.matrix_type_name(t);
                let load = self.template("__slang_simdgroup_load", METAL_LOAD);
                let (place, stride) = self.metal_lines(i, args, types, t);
                let turned = self.is_by_columns(i);
                Expr::call(
                    &text!("{load}<{name}>"),
                    &[place, stride, text!("{turned}")],
                )
            }
            Op::CoopMatStore if is_metal => {
                let (place, stride) = self.metal_lines(i, args, types, types[4]);
                let turned = self.is_by_columns(i);
                Expr::call(
                    "simdgroup_store",
                    &[
                        texts[4].clone(),
                        place,
                        stride,
                        "ulong2(0)".into(),
                        text!("{turned}"),
                    ],
                )
            }
            Op::CoopMatLoad | Op::CoopMatStore => {
                let of = if inst.op == Op::CoopMatLoad {
                    t
                } else {
                    types[4]
                };
                let is_raw = matches!(types[0], Type::ByteBuffer { .. });
                let size = match of.scalar() {
                    Some(s) if is_raw => s.bits() / 8,
                    _ => 1,
                };
                let [element, stride] =
                    [1, 2].map(|k| self.scaled(&args[k], body.args(i)[k], size));
                let order = match self.is_by_columns(i) {
                    true => "dx::linalg::MatrixLayout::ColMajor",
                    false => "dx::linalg::MatrixLayout::RowMajor",
                };
                let is_whole = body.args(i)[0].as_const::<ConstId>().is_some();
                if !is_raw && !is_whole {
                    // A template cannot take a part of a variable, because DXC forgets where the part is.
                    self.unsupported(
                        "a cooperative matrix in a part of a groupshared variable in HLSL",
                    );
                }
                let given = [texts[0].clone(), element, stride, order.into()];
                let align = match is_raw {
                    true => self.alignment(body.args(i)[1], of),
                    false => Text::new(),
                };
                if inst.op == Op::CoopMatStore {
                    return Expr::call(&text!("{}.Store{align}", args[4].primary()), &given);
                }
                let name = self.matrix_type_name(t);
                Expr::call(&text!("{name}::Load{align}"), &given)
            }
            op => {
                self.unsupported(format_args!("`{}` in {}", op.name(), self.lang.name()));
                Expr::atom("0")
            }
        }
    }
    /// The statement that changes one number of a matrix.
    pub fn set_in_matrix(&mut self, matrix: &Expr, index: &Expr, value: &Expr) {
        let (index, value) = (index.arg(self.lang), value.arg(self.lang));
        self.put(text!("{}.Set({index}, {value});", matrix.primary()));
    }
    /// Whether the columns of the matrix follow each other in memory.
    fn is_by_columns(&mut self, i: InstId) -> bool {
        let order = self.fixed(self.body().args(i)[3]);
        if order.is_none() {
            self.unsupported("a cooperative matrix whose order in memory is not a constant");
        }
        order == Some(1)
    }
    /// The argument that says how a matrix lies in a buffer, unless it is the one that the header assumes.
    fn alignment(&mut self, element: Val, of: Type) -> Text {
        let Type::CoopMat {
            scalar, rows, cols, ..
        } = of
        else {
            return Text::new();
        };
        let bytes = scalar.bits() / 8;
        let first = self.fixed(element).map(|n| n * u64::from(bytes));
        let own = coop::alignment(first, rows, cols, bytes);
        let assumed = (rows.min(cols) * bytes).next_multiple_of(4).clamp(4, 16);
        match own == assumed {
            true => Text::new(),
            false => text!("<{own}>"),
        }
    }
    /// A number of elements in smaller units.
    fn scaled(&mut self, x: &Expr, v: Val, by: u32) -> Text {
        if by == 1 {
            return x.arg(self.lang);
        }
        let number = |e: &Self, n: u64| super::literal::scalar(e.lang, Scalar::U32, n);
        if let Some(n) = self.fixed(v).and_then(|n| n.checked_mul(by.into()))
            && n <= u32::MAX.into()
        {
            return number(self, n).text;
        }
        let by = number(self, by.into());
        Expr::infix(self.lang, "*", Prec::Multiplicative, x, &by).text
    }
    /// The address of the first number of a matrix, and the numbers from one line to the next.
    fn metal_lines(&mut self, i: InstId, args: &[Expr], types: &[Type], of: Type) -> (Text, Text) {
        let body = self.body();
        let scalar = of.scalar().unwrap_or(Scalar::F32);
        let bits = |t: Type| t.width().unwrap_or(1) * t.scalar().map_or(32, Scalar::bits);
        // What the place holds, and an address that steps over such elements.
        let (step, address, space) = match types[0] {
            Type::Ptr { to, space } => {
                let space = if space == Space::Device {
                    "device"
                } else {
                    "threadgroup"
                };
                match self.m.ty(to) {
                    Type::Array { elem, .. } => {
                        let index = args[1].arg(self.lang);
                        let first = args[0].index(&index);
                        let address = Expr::new(self.address(&first), Prec::Prefix);
                        (bits(self.m.ty(elem)), address, space)
                    }
                    t => {
                        let first = Expr::new(self.address(&args[0]), Prec::Prefix);
                        let address = Expr::infix(self.lang, "+", Prec::Additive, &first, &args[1]);
                        (bits(t), address, space)
                    }
                }
            }
            Type::StructuredBuffer { elem, .. } => {
                let first = &args[0];
                let address = Expr::infix(self.lang, "+", Prec::Additive, first, &args[1]);
                (bits(self.m.ty(elem)), address, "device")
            }
            _ => {
                // A raw buffer is a list of words, but its elements here are numbers of the matrix.
                let name = super::types::scalar_name(self.lang, scalar);
                let first = text!("(const device {name}*)({})", args[0].arg(self.lang));
                let first = Expr::new(first, Prec::Prefix);
                let address = Expr::infix(self.lang, "+", Prec::Additive, &first, &args[1]);
                (scalar.bits(), address, "device")
            }
        };
        let name = super::types::scalar_name(self.lang, scalar);
        let is_read = if body.insts[i].op == Op::CoopMatLoad {
            "const "
        } else {
            ""
        };
        let address = text!("({is_read}{space} {name}*)({})", address.text);
        let stride = &args[2];
        let own = scalar.bits();
        let stride = match step % own {
            0 => self.scaled(stride, body.args(i)[2], step / own),
            _ => {
                self.unsupported("a cooperative matrix among smaller numbers than its own in MSL");
                stride.arg(self.lang)
            }
        };
        (address, stride)
    }
}
