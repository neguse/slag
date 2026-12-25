//! Products of cooperative vectors with matrices in memory, for HLSL.
//!
//! They need the header with types for matrices of shader model 6.10.
//! Templates of our own give every product a form that is an expression.

use super::Emitter;
use super::expr::{Expr, Prec};
use slag_base::{List, Text, text};
use slag_ir::coop::{mul, outer};
use slag_ir::*;

const MULTIPLY: &str = "\
template<typename R, dx::linalg::ComponentEnum MatDT, uint M, uint K, dx::linalg::MatrixLayoutEnum Layout, typename Input>
vector<R, M> NAME(Input input, ByteAddressBuffer matBuf, uint matOff, uint stride)
{
    using MatTy = dx::linalg::Matrix<MatDT, M, K, dx::linalg::MatrixUse::A, dx::linalg::MatrixScope::Thread>;
    return dx::linalg::MultiplyAdd<R>(MatTy::template Load<Layout>(matBuf, matOff, stride), input, (vector<R, M>)0);
}
";
const MULTIPLY_ADD: &str = "\
template<typename R, dx::linalg::ComponentEnum MatDT, uint M, uint K, dx::linalg::MatrixLayoutEnum Layout, dx::linalg::ComponentEnum BiasDT, typename Input>
vector<R, M> NAME(Input input, ByteAddressBuffer matBuf, uint matOff, uint stride, ByteAddressBuffer biasBuf, uint biasOff)
{
    using MatTy = dx::linalg::Matrix<MatDT, M, K, dx::linalg::MatrixUse::A, dx::linalg::MatrixScope::Thread>;
    dx::linalg::VectorRef<BiasDT, M> bias = { biasBuf, biasOff };
    return dx::linalg::MultiplyAdd<R>(MatTy::template Load<Layout>(matBuf, matOff, stride), input, bias);
}
";
const OUTER_PRODUCT: &str = "\
template<dx::linalg::ComponentEnum MatDT, typename T, uint M, uint N>
void NAME(vector<T, M> a, vector<T, N> b, RWByteAddressBuffer matBuf, uint matOff)
{
    dx::linalg::Matrix<MatDT, M, N, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Thread> acc = dx::linalg::OuterProduct<MatDT>(a, b);
    acc.InterlockedAccumulate(matBuf, matOff);
}
";
const ACCUMULATE: &str = "\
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
        let texts: List<Text> = args.iter().map(|a| a.arg(self.lang)).collect();
        let fixed: List<Option<u64>> = vals.iter().map(|&v| self.fixed(v)).collect();
        match op {
            Op::CoopSum => {
                let name = self.template("__slang_linalg_VectorAccumulate", ACCUMULATE);
                let (scalar, len) = vector_of(types[2]);
                let name = text!("{name}<{}, {len}>", self.scalar_text(scalar));
                Expr::call(&name, &[&texts[2], &texts[0], &texts[1]].map(Text::clone))
            }
            Op::CoopOuter => {
                let name = self.template("__slang_linalg_OuterProductAccumulate", OUTER_PRODUCT);
                let ((scalar, rows), (_, columns)) = (vector_of(types[2]), vector_of(types[3]));
                let name = text!(
                    "{name}<{}, {}, {rows}, {columns}>",
                    self.component(fixed[outer::KIND]),
                    self.scalar_text(scalar)
                );
                let given: List<Text> = [2, 3, 0, 1].map(|k| texts[k].clone()).into();
                Expr::call(&name, &given)
            }
            _ => self.product(args, &texts, &fixed, types, t),
        }
    }

    fn product(
        &mut self,
        args: &[Expr],
        texts: &[Text],
        fixed: &[Option<u64>],
        types: &[Type],
        t: Type,
    ) -> Expr {
        let bias = args.get(mul::BIAS).is_some();
        let name = match bias {
            false => self.template("__slang_linalg_Mul", MULTIPLY),
            true => self.template("__slang_linalg_MulAdd", MULTIPLY_ADD),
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
            self.component(fixed[mul::MATRIX_KIND]),
            text!("{rows}"),
            text!("{columns}"),
        ]);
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
        let input = (&args[mul::INPUT], types[mul::INPUT], fixed[mul::INPUT_KIND]);
        let mut given = List::from([self.interpreted(input.0, input.1, input.2, columns)]);
        given.extend([texts[mul::MATRIX].clone(), texts[mul::MATRIX + 1].clone()]);
        // Where the driver arranges the numbers, a stride means nothing, and the header wants to see none.
        given.push(match order {
            MatrixOrder::Inference | MatrixOrder::Training => "0U".into(),
            MatrixOrder::Rows | MatrixOrder::Columns => texts[mul::STRIDE].clone(),
        });
        if bias {
            of.push(self.component(fixed[mul::BIAS_KIND]));
            given.extend([texts[mul::BIAS].clone(), texts[mul::BIAS + 1].clone()]);
        }
        Expr::call(&text!("{name}<{}>", Text::joined(&of, ", ")), &given)
    }

    /// The input of a product with what its elements stand for, in the types of the header.
    fn interpreted(&mut self, input: &Expr, ty: Type, kind: Option<u64>, columns: u64) -> Text {
        let kind_text = self.component(kind);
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
        let from = self.component(own.map(|k| k as u64));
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
    pub fn component(&mut self, kind: Option<u64>) -> Text {
        use Component::*;
        let Some(&kind) = kind.and_then(|n| Component::ALL.get(n as usize)) else {
            self.unsupported(
                "a cooperative vector or matrix whose component type is not a constant",
            );
            return "0".into();
        };
        let name = match kind {
            E4M3 => "F8_E4M3FN",
            E5M2 => "F8_E5M2",
            F16 => "F16",
            F32 => "F32",
            F64 => "F64",
            I8 | PackedI8 => "I8",
            I16 => "I16",
            I32 => "I32",
            I64 => "I64",
            U8 | PackedU8 => "U8",
            U16 => "U16",
            U32 => "U32",
            U64 => "U64",
        };
        text!("dx::linalg::ComponentType::{name}")
    }
}

fn vector_of(t: Type) -> (Scalar, u32) {
    match t {
        Type::CoopVec { scalar, len } => (scalar, len),
        t => (t.scalar().unwrap_or(Scalar::F32), 1),
    }
}
