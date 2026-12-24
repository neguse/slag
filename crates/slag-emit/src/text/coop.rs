//! Products of cooperative vectors with matrices in memory, for HLSL.
//!
//! Shader model 6.9 has functions of the compiler for them, and 6.10 has a header with types for matrices.
//! Templates of our own hide the difference, and give every product a form that is an expression.

use super::Emitter;
use super::expr::{Expr, Prec};
use slag_base::{List, Text, text};
use slag_ir::coop::{mul, outer};
use slag_ir::*;

const MULTIPLY: &str = "\
template<typename R, dx::linalg::DataType MatDT, uint M, uint K, dx::linalg::MatrixLayout Layout, bool Transposed, dx::linalg::DataType InputDT, typename T, uint N, typename Buf>
vector<R, M> NAME(vector<T, N> input, bool isInputUnsigned, bool isUnsigned, Buf matBuf, uint matOff, uint stride)
{
    vector<R, M> __slang_r;
    __builtin_MatVecMul(__slang_r, isUnsigned, input, isInputUnsigned, InputDT, matBuf, matOff, MatDT, M, K, Layout, Transposed, stride);
    return __slang_r;
}
";
const MULTIPLY_ADD: &str = "\
template<typename R, dx::linalg::DataType MatDT, uint M, uint K, dx::linalg::MatrixLayout Layout, bool Transposed, dx::linalg::DataType InputDT, dx::linalg::DataType BiasDT, typename T, uint N, typename Buf, typename BiasBuf>
vector<R, M> NAME(vector<T, N> input, bool isInputUnsigned, bool isUnsigned, Buf matBuf, uint matOff, uint stride, BiasBuf biasBuf, uint biasOff)
{
    vector<R, M> __slang_r;
    __builtin_MatVecMulAdd(__slang_r, isUnsigned, input, isInputUnsigned, InputDT, matBuf, matOff, MatDT, M, K, Layout, Transposed, stride, biasBuf, biasOff, BiasDT);
    return __slang_r;
}
";
const OUTER_PRODUCT: &str = "\
template<dx::linalg::DataType MatDT, typename T, uint M, uint N>
void NAME(vector<T, M> a, vector<T, N> b, RWByteAddressBuffer matBuf, uint matOff, uint stride)
{
    __builtin_OuterProductAccumulate(a, b, matBuf, matOff, MatDT, dx::linalg::MATRIX_LAYOUT_OUTER_PRODUCT_OPTIMAL, stride);
}
";
const ACCUMULATE: &str = "\
template<typename T, uint N>
void NAME(vector<T, N> inputVec, RWByteAddressBuffer buffer, uint offset)
{
    __builtin_VectorAccumulate(inputVec, buffer, offset);
}
";

const MULTIPLY_6_10: &str = "\
template<typename R, dx::linalg::ComponentEnum MatDT, uint M, uint K, dx::linalg::MatrixLayoutEnum Layout, typename Input>
vector<R, M> NAME(Input input, ByteAddressBuffer matBuf, uint matOff, uint stride)
{
    using MatTy = dx::linalg::Matrix<MatDT, M, K, dx::linalg::MatrixUse::A, dx::linalg::MatrixScope::Thread>;
    return dx::linalg::MultiplyAdd<R>(MatTy::template Load<Layout>(matBuf, matOff, stride), input, (vector<R, M>)0);
}
";
const MULTIPLY_ADD_6_10: &str = "\
template<typename R, dx::linalg::ComponentEnum MatDT, uint M, uint K, dx::linalg::MatrixLayoutEnum Layout, dx::linalg::ComponentEnum BiasDT, typename Input>
vector<R, M> NAME(Input input, ByteAddressBuffer matBuf, uint matOff, uint stride, ByteAddressBuffer biasBuf, uint biasOff)
{
    using MatTy = dx::linalg::Matrix<MatDT, M, K, dx::linalg::MatrixUse::A, dx::linalg::MatrixScope::Thread>;
    dx::linalg::VectorRef<BiasDT, M> bias = { biasBuf, biasOff };
    return dx::linalg::MultiplyAdd<R>(MatTy::template Load<Layout>(matBuf, matOff, stride), input, bias);
}
";
const OUTER_PRODUCT_6_10: &str = "\
template<dx::linalg::ComponentEnum MatDT, typename T, uint M, uint N>
void NAME(vector<T, M> a, vector<T, N> b, RWByteAddressBuffer matBuf, uint matOff)
{
    dx::linalg::Matrix<MatDT, M, N, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Thread> acc = dx::linalg::OuterProduct<MatDT>(a, b);
    acc.InterlockedAccumulate(matBuf, matOff);
}
";
const ACCUMULATE_6_10: &str = "\
template<typename T, uint N>
void NAME(vector<T, N> inputVec, RWByteAddressBuffer buffer, uint offset)
{
    dx::linalg::InterlockedAccumulate(buffer, offset, inputVec);
}
";

/// The kind of numbers that a type stands for.
pub fn kind_of(s: Scalar) -> Option<Component> {
    let mut all = Component::ALL.iter().copied();
    all.find(|k| k.packed() == 1 && k.scalar() == s)
}

impl Emitter<'_> {
    pub fn matrix_in_memory(&mut self, i: InstId, args: &[Expr], types: &[Type], t: Type) -> Expr {
        let body = self.body();
        let (op, vals) = (body.insts[i].op, body.args(i));
        // The library asks for these only where they exist. Another target gets here when a program has been told to ignore what it lacks.
        if self.lang != Lang::Hlsl {
            self.lacks_operation(op.name());
            return Expr::atom("0");
        }
        self.head("#include <dx/linalg.h>");
        let is_header = self.platform.version >= (6, 10);
        let texts: List<Text> = args.iter().map(|a| a.arg(self.lang)).collect();
        let fixed: List<Option<u64>> = vals.iter().map(|&v| self.fixed(v)).collect();
        match op {
            Op::CoopSum => {
                let text = if is_header {
                    ACCUMULATE_6_10
                } else {
                    ACCUMULATE
                };
                let name = self.template("__slang_linalg_VectorAccumulate", text);
                let (scalar, len) = vector_of(types[2]);
                let name = text!("{name}<{}, {len}>", self.scalar_text(scalar));
                Expr::call(&name, &[&texts[2], &texts[0], &texts[1]].map(Text::clone))
            }
            Op::CoopOuter => {
                let text = if is_header {
                    OUTER_PRODUCT_6_10
                } else {
                    OUTER_PRODUCT
                };
                let name = self.template("__slang_linalg_OuterProductAccumulate", text);
                let ((scalar, rows), (_, columns)) = (vector_of(types[2]), vector_of(types[3]));
                let name = text!(
                    "{name}<{}, {}, {rows}, {columns}>",
                    self.component(fixed[outer::KIND], is_header),
                    self.scalar_text(scalar)
                );
                let mut given = List::from([2, 3, 0, 1]);
                if !is_header {
                    given.push(outer::STRIDE);
                }
                let given: List<Text> = given.iter().map(|&k| texts[k].clone()).collect();
                Expr::call(&name, &given)
            }
            _ => self.product(args, &texts, &fixed, types, t, is_header),
        }
    }

    fn product(
        &mut self,
        args: &[Expr],
        texts: &[Text],
        fixed: &[Option<u64>],
        types: &[Type],
        t: Type,
        is_header: bool,
    ) -> Expr {
        let bias = args.get(mul::BIAS).is_some();
        let name = match (bias, is_header) {
            (false, false) => self.template("__slang_linalg_Mul", MULTIPLY),
            (false, true) => self.template("__slang_linalg_Mul", MULTIPLY_6_10),
            (true, false) => self.template("__slang_linalg_MulAdd", MULTIPLY_ADD),
            (true, true) => self.template("__slang_linalg_MulAdd", MULTIPLY_ADD_6_10),
        };
        let (Some(columns), Some(order), Some(transposed)) = (
            fixed[mul::COLUMNS],
            fixed[mul::ORDER].and_then(|n| MatrixOrder::ALL.get(n as usize).copied()),
            fixed[mul::TRANSPOSED],
        ) else {
            self.unsupported(
                "a matrix whose layout, number of columns or transposition is not a constant",
            );
            return Expr::atom("0");
        };
        let transposed = transposed != 0;
        let (result, rows) = vector_of(t);
        let mut of = List::from([
            Text::from(self.scalar_text(result)),
            self.component(fixed[mul::MATRIX_KIND], is_header),
            text!("{rows}"),
            text!("{columns}"),
        ]);
        let mut given: List<Text> = List::new();
        if is_header {
            of.push(text!(
                "dx::linalg::MatrixLayout::{}",
                match (order, transposed) {
                    (MatrixOrder::Rows, false) | (MatrixOrder::Columns, true) => "RowMajor",
                    (MatrixOrder::Rows, true) | (MatrixOrder::Columns, false) => "ColMajor",
                    (MatrixOrder::Inference, false) => "MulOptimal",
                    (MatrixOrder::Inference, true) => "MulOptimalTranspose",
                    (MatrixOrder::Training, false) => "OuterProductOptimal",
                    (MatrixOrder::Training, true) => "OuterProductOptimalTranspose",
                }
            ));
            given.push(self.interpreted(
                &args[mul::INPUT],
                types[mul::INPUT],
                fixed[mul::INPUT_KIND],
                columns,
            ));
        } else {
            of.push(text!(
                "dx::linalg::MATRIX_LAYOUT_{}",
                match order {
                    MatrixOrder::Rows => "ROW_MAJOR",
                    MatrixOrder::Columns => "COLUMN_MAJOR",
                    MatrixOrder::Inference => "MUL_OPTIMAL",
                    MatrixOrder::Training => "OUTER_PRODUCT_OPTIMAL",
                }
            ));
            of.push(text!("{transposed}"));
            of.push(self.component(fixed[mul::INPUT_KIND], is_header));
            given.push(texts[mul::INPUT].clone());
            let is_unsigned = |s: Scalar| s.is_int() && !s.is_signed();
            given.push(text!("{}", is_unsigned(vector_of(types[mul::INPUT]).0)));
            given.push(text!("{}", is_unsigned(result)));
        }
        given.extend([texts[mul::MATRIX].clone(), texts[mul::MATRIX + 1].clone()]);
        // Where the driver arranges the numbers, a stride means nothing, and the header wants to see none.
        given.push(match order {
            MatrixOrder::Inference | MatrixOrder::Training if is_header => "0U".into(),
            _ => texts[mul::STRIDE].clone(),
        });
        if bias {
            of.push(self.component(fixed[mul::BIAS_KIND], is_header));
            given.extend([texts[mul::BIAS].clone(), texts[mul::BIAS + 1].clone()]);
        }
        Expr::call(&text!("{name}<{}>", Text::joined(&of, ", ")), &given)
    }

    /// The input of a product with what its elements stand for, in the types of the header.
    fn interpreted(&mut self, input: &Expr, ty: Type, kind: Option<u64>, columns: u64) -> Text {
        let kind_text = self.component(kind, true);
        let kind = kind.and_then(|k| Component::ALL.get(k as usize).copied());
        let (scalar, len) = vector_of(ty);
        if kind.is_some_and(|k| k.packed() > 1) {
            // The header wants exactly as many words as the columns fill.
            let words = columns.div_ceil(4);
            let fits = scalar == Scalar::U32 && words == len as u64;
            let input = match fits {
                true => input.arg(self.lang),
                false => text!("(vector<uint, {words}>){}", input.at(Prec::Prefix)),
            };
            return text!("dx::linalg::MakeInterpretedVector<{kind_text}>({input})");
        }
        let input = input.arg(self.lang);
        let own = kind_of(scalar);
        if own == kind {
            return text!("dx::linalg::MakeInterpretedVector<{kind_text}>({input})");
        }
        let from = self.component(own.map(|k| k as u64), true);
        text!("dx::linalg::Convert<{kind_text}, {from}>({input})")
    }

    /// Declares a template once. Names with two underscores in front are never given to anything in the program.
    pub fn template(&mut self, name: &'static str, text: &str) -> &'static str {
        if !self.helpers.contains_key(name) {
            let (start, end) = text.split_once("NAME").unwrap_or((text, ""));
            self.decls.push_str(&text!("{start}{name}{end}\n"));
            self.helpers.insert(name, name.into());
        }
        name
    }
    fn scalar_text(&mut self, s: Scalar) -> &'static str {
        super::types::scalar_name(self.lang, s)
    }
    pub fn fixed(&self, v: Val) -> Option<u64> {
        let Operand::Const(c) = v.operand::<ConstId>() else {
            return None;
        };
        match self.m.consts.get(c) {
            Const::Scalar(_, n) => Some(*n),
            Const::Zero(_) => Some(0),
            _ => None,
        }
    }
    /// The name of a kind of numbers.
    pub fn component(&mut self, kind: Option<u64>, is_header: bool) -> Text {
        use Component::*;
        let Some(&kind) = kind.and_then(|n| Component::ALL.get(n as usize)) else {
            self.unsupported(
                "a cooperative vector or matrix whose component type is not a constant",
            );
            return "0".into();
        };
        let (old, new) = match kind {
            E4M3 => ("FLOAT8_E4M3", "F8_E4M3FN"),
            E5M2 => ("FLOAT8_E5M2", "F8_E5M2"),
            F16 => ("FLOAT16", "F16"),
            F32 => ("FLOAT32", "F32"),
            F64 => ("", "F64"),
            I8 => ("SINT8", "I8"),
            I16 => ("SINT16", "I16"),
            I32 => ("SINT32", "I32"),
            I64 => ("", "I64"),
            PackedI8 => ("SINT8_T4_PACKED", "I8"),
            U8 => ("UINT8", "U8"),
            U16 => ("UINT16", "U16"),
            U32 => ("UINT32", "U32"),
            U64 => ("", "U64"),
            PackedU8 => ("UINT8_T4_PACKED", "U8"),
        };
        if is_header {
            return text!("dx::linalg::ComponentType::{new}");
        }
        if old.is_empty() {
            self.unsupported(format_args!(
                "a cooperative vector or matrix with numbers of 64 bits in HLSL before version 6.10"
            ));
        }
        text!("dx::linalg::DATA_TYPE_{old}")
    }
}

fn vector_of(t: Type) -> (Scalar, u32) {
    match t {
        Type::CoopVec { scalar, len } => (scalar, len),
        t => (t.scalar().unwrap_or(Scalar::F32), 1),
    }
}
