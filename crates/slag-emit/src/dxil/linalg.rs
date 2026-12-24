//! Products of vectors with matrices, which the hardware calculates from shader model 6.10 on.
//!
//! These operations work on whole vectors, unlike everything else that is written here.
//! A matrix is a value whose numbers only the driver sees. Its type says what they are, how many, and what the matrix is for.

use super::emit::Emitter;
use super::ir::{Attribute, Const, Op, Ty, TyId, Value, attribute};
use super::resource::Handle;
use super::table::{OPS, op};
use super::{ir, resource};
use slag_base::{List, Text, list, text};
use slag_ir::coop::{mul, outer};
use slag_ir::{Component, Inst, MatrixOrder, Scalar, TypeId, Val};

/// What a matrix is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Use {
    Left = 0,
    Right = 1,
    Sum = 2,
}

/// The threads that have a matrix together.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Owner {
    Thread = 0,
    Wave = 1,
    Group = 2,
}

/// What the type of a matrix says.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shape {
    pub kind: Component,
    pub rows: u32,
    pub columns: u32,
    pub used: Use,
    pub owner: Owner,
}

/// What the place of a matrix of one thread is a multiple of, and that of a vector to which something is added.
const MATRIX_ALIGNMENT: u32 = 128;
const VECTOR_ALIGNMENT: u32 = 64;

/// The number of a kind of numbers. How many of them share an element of a vector is no part of it.
pub fn number(kind: Component) -> u32 {
    match kind {
        Component::I8 | Component::PackedI8 => 19,
        Component::U8 | Component::PackedU8 => 20,
        Component::E4M3 => 21,
        Component::E5M2 => 22,
        _ => resource::component(kind.scalar()),
    }
}

/// The number for the order in which a matrix lies in a buffer.
///
/// A transposed matrix has the other order. The last four numbers are orders that only the driver knows.
fn order(order: MatrixOrder, transposed: bool) -> u32 {
    match (order, transposed) {
        (MatrixOrder::Rows, false) | (MatrixOrder::Columns, true) => 0,
        (MatrixOrder::Rows, true) | (MatrixOrder::Columns, false) => 1,
        (MatrixOrder::Inference, _) => 2 + transposed as u32,
        (MatrixOrder::Training, _) => 4 + transposed as u32,
    }
}

/// The scalar that an element of a vector of such numbers has, and how many numbers it holds.
fn element(kind: Component) -> (Scalar, u32) {
    match kind.scalar().bits() {
        8 => (Scalar::U32, 4),
        _ => (kind.scalar(), 1),
    }
}

impl Emitter<'_> {
    pub fn linear_algebra(&mut self, i: &Inst, args: &[Val]) {
        match i.op {
            slag_ir::Op::CoopMul => self.multiply(i, args),
            slag_ir::Op::CoopOuter => self.add_outer_product(args),
            _ => {
                let Some(buffer) = self.handle_of(args.first()) else {
                    return;
                };
                let at = self.index(args[1]);
                let (v, _) = self.operand(args[2]);
                let align = self.int(VECTOR_ALIGNMENT);
                let args = [buffer.value, at, align, v];
                let void = self.t.void;
                self.linalg(op::LIN_ALG_VECTOR_ACCUMULATE_TO_DESCRIPTOR, void, &args);
            }
        }
    }
    fn multiply(&mut self, i: &Inst, args: &[Val]) {
        let place = args.get(mul::MATRIX);
        let fixed = [mul::COLUMNS, mul::ORDER, mul::TRANSPOSED].map(|k| self.fixed(args[k]));
        let kinds = [mul::INPUT_KIND, mul::MATRIX_KIND].map(|k| self.kind_of(args[k]));
        let (
            Some(buffer),
            [Some(columns), Some(place_order), Some(transposed)],
            [Some(kind), Some(matrix_kind)],
        ) = (self.handle_of(place), fixed, kinds)
        else {
            self.unsupported("a matrix whose shape is not a constant in DXIL");
            return;
        };
        let Some(r) = i.results.first() else { return };
        let result = self.scalar_in(self.b.values[r]);
        let rows = self.leaf_count(self.b.values[r]) as u32;
        let shape = Shape {
            kind: matrix_kind,
            rows,
            columns,
            used: Use::Left,
            owner: Owner::Thread,
        };
        let at = self.index(args[mul::MATRIX + 1]);
        let place_order = MatrixOrder::ALL[place_order as usize % MatrixOrder::ALL.len()];
        // Where the driver arranges the numbers, a stride means nothing, and the operation wants to see none.
        let stride = match place_order {
            MatrixOrder::Rows | MatrixOrder::Columns => self.index(args[mul::STRIDE]),
            _ => self.int(0),
        };
        let place_order = self.int(order(place_order, transposed != 0));
        let align = self.int(MATRIX_ALIGNMENT);
        let ty = self.matrix_type(shape);
        let given = [buffer.value, at, stride, place_order, align];
        let matrix = self.linalg(op::LIN_ALG_MATRIX_LOAD_FROM_DESCRIPTOR, ty, &given);

        let input = self.interpreted(args[mul::INPUT], kind, columns);
        let is_signed = self.bit(has_sign(result));
        let kind = self.int(number(kind));
        let mut given = list![matrix, is_signed, input, kind];
        let mut op = op::LIN_ALG_MAT_VEC_MUL;
        if let Some(&bias) = args.get(mul::BIAS) {
            let at = args[mul::BIAS + 1];
            let (Some(buffer), Some(kind)) = (
                self.handle_of(Some(&bias)),
                self.kind_of(args[mul::BIAS_KIND]),
            ) else {
                self.unsupported("a bias whose type is not a constant in DXIL");
                return;
            };
            given.push(self.bias(&buffer, at, kind, result, rows));
            op = op::LIN_ALG_MAT_VEC_MUL_ADD;
        }
        let ty = self.t.scalar(result);
        let ty = self.out.add_type(Ty::Vector(rows, ty));
        let v = self.linalg(op, ty, &given);
        let numbers = self.numbers_of(v, rows);
        self.give(i, &numbers);
    }
    fn add_outer_product(&mut self, args: &[Val]) {
        let (Some(buffer), Some(kind)) = (
            self.handle_of(args.first()),
            self.kind_of(args[outer::KIND]),
        ) else {
            self.unsupported("a matrix whose shape is not a constant in DXIL");
            return;
        };
        let at = self.index(args[1]);
        let ((a, rows), (b, columns)) = (self.operand(args[2]), self.operand(args[3]));
        let shape = Shape {
            kind,
            rows,
            columns,
            used: Use::Sum,
            owner: Owner::Thread,
        };
        let numbers = self.scalar_in(self.type_id(args[2]));
        let is_signed = self.bit(has_sign(numbers));
        let ty = self.matrix_type(shape);
        let given = [is_signed, a, b];
        let matrix = self.linalg(op::LIN_ALG_MATRIX_OUTER_PRODUCT, ty, &given);
        // The library asks for this only where the driver chooses the order, and then there is no stride.
        let order = self.int(order(MatrixOrder::Training, false));
        let (stride, align) = (self.int(0), self.int(MATRIX_ALIGNMENT));
        let given = [matrix, buffer.value, at, stride, order, align];
        let void = self.t.void;
        self.linalg(op::LIN_ALG_MATRIX_ACCUMULATE_TO_DESCRIPTOR, void, &given);
    }

    /// The input of a product in the form that its kind of numbers has in a vector.
    fn interpreted(&mut self, input: Val, kind: Component, columns: u32) -> Value {
        let own = self.scalar_in(self.type_id(input));
        let mut numbers = self.leaves(input);
        if kind.packed() > 1 {
            // The operation wants exactly as many words as the columns fill.
            numbers.truncate(columns.div_ceil(4) as usize);
            let words = numbers.iter().map(|&v| self.convert(own, Scalar::U32, v));
            let words: List<Value> = words.collect();
            return self.vector_of(self.t.int, &words);
        }
        let v = self.vector_of(self.t.scalar(own), &numbers);
        self.converted(v, numbers.len() as u32, own, kind)
    }
    /// A vector of one scalar as a vector of another kind of numbers.
    fn converted(&mut self, v: Value, len: u32, from: Scalar, kind: Component) -> Value {
        if kind.scalar() == from {
            return v;
        }
        let Some(own) = kind_for(from) else {
            self.unsupported("a vector of such numbers in DXIL");
            return v;
        };
        let (scalar, together) = element(kind);
        let ty = Ty::Vector(len.div_ceil(together), self.t.scalar(scalar));
        let ty = self.out.add_type(ty);
        let (from, to) = (self.int(number(own)), self.int(number(kind)));
        self.linalg(op::LIN_ALG_CONVERT, ty, &[v, from, to])
    }
    /// What is added to a product: numbers of any kind from a buffer, in the type of the result.
    fn bias(&mut self, buffer: &Handle, at: Val, kind: Component, to: Scalar, len: u32) -> Value {
        let (scalar, together) = element(kind);
        let words = len.div_ceil(together);
        let numbers = self.load_run(buffer, at, scalar, words);
        let v = self.vector_of(self.t.scalar(scalar), &numbers);
        if kind.scalar() == to {
            return v;
        }
        let Some(own) = kind_for(to) else {
            self.unsupported("a product of such numbers in DXIL");
            return v;
        };
        // All numbers of the last word are converted, even when the vector ends before it does.
        let all = words * together;
        let element = self.t.scalar(to);
        let ty = self.out.add_type(Ty::Vector(all, element));
        let (from, to) = (self.int(number(kind)), self.int(number(own)));
        let v = self.linalg(op::LIN_ALG_CONVERT, ty, &[v, from, to]);
        if all == len {
            return v;
        }
        let numbers = self.numbers_of(v, len);
        self.vector_of(element, &numbers)
    }

    // Vectors and matrices as values of DXIL.

    /// A vector operand as one value, and how many numbers it has.
    fn operand(&mut self, v: Val) -> (Value, u32) {
        let numbers = self.leaves(v);
        let s = self.scalar_in(self.type_id(v));
        (
            self.vector_of(self.t.scalar(s), &numbers),
            numbers.len() as u32,
        )
    }
    pub fn vector_of(&mut self, element: TyId, numbers: &[Value]) -> Value {
        self.note_16(element);
        let ty = Ty::Vector(numbers.len() as u32, element);
        let ty = self.out.add_type(ty);
        if numbers.iter().all(|&v| self.is_constant(v)) {
            let is_zero = |v: &Value| match *v {
                Value::Const(c) => matches!(self.out.constant(c), Const::Null(_)),
                _ => false,
            };
            let all = match numbers.iter().all(is_zero) {
                true => Const::Null(ty),
                false => Const::Aggregate(ty, numbers.into()),
            };
            return self.out.add_const(all);
        }
        let mut v = self.undef(ty);
        for (k, &x) in numbers.iter().enumerate() {
            let k = self.int(k as u32);
            v = self.inst(Op::InsertElement, ty, &[v, x, k], 0);
        }
        v
    }
    /// The first numbers of a vector.
    pub fn numbers_of(&mut self, v: Value, count: u32) -> List<Value> {
        let element = match *self.out.ty(self.type_of(v)) {
            Ty::Vector(_, t) => t,
            _ => self.t.void,
        };
        let one = |k| {
            let k = self.int(k);
            self.inst(Op::ExtractElement, element, &[v, k], 0)
        };
        (0..count).map(one).collect()
    }
    /// The type of a matrix. The module lists all of them with what they mean, because the type itself is only a name.
    pub fn matrix_type(&mut self, m: Shape) -> TyId {
        let numbers = [
            number(m.kind),
            m.rows,
            m.columns,
            m.used as u32,
            m.owner as u32,
        ];
        let [kind, rows, columns, used, owner] = numbers;
        let name = text!("dx.types.LinAlgMatrixC{kind}M{rows}N{columns}U{used}S{owner}");
        let address = self.out.ptr(self.t.byte, 0);
        let ty = self.known_struct(&name, list![address]);
        self.matrices.insert(ty, m);
        let example = self.undef(ty);
        let mut items = list![Some(self.out.md_value(ty, example))];
        items.extend(numbers.map(|n| Some(self.out.md_int(32, n))));
        let node = self.out.md_node(items);
        const NAME: &str = "dx.targetTypes";
        let listed = self
            .out
            .named
            .iter()
            .any(|(n, l)| n.as_str() == NAME && l.contains(&node));
        if !listed {
            self.out.add_named(NAME, node);
        }
        ty
    }
    /// Calls an operation that has a function for each combination of the types of its result and its operands.
    pub fn linalg(&mut self, op: u16, ret: TyId, args: &[Value]) -> Value {
        let row = &OPS[op as usize];
        self.need(row.minor, "a product with a cooperative matrix");
        if row.stages != 0 && row.stages & self.stage_bit() == 0 {
            let stage = self.stage().name();
            self.unsupported(text!("'{}' of DXIL in a {stage} shader", row.name));
        }
        let number = self.int(op as u32);
        let mut all = list![number];
        all.extend_from_slice(args);
        let params: List<TyId> = all.iter().map(|&v| self.type_of(v)).collect();
        params.iter().for_each(|&t| self.note_16(t));
        // The letters of the table stand for the result and the operands. Those of these two are different in each function.
        let mut name = text!("dx.op.{}", row.class);
        let types = [ret].into_iter().chain(params[1..].iter().copied());
        for (letter, t) in row.types.chars().zip(types) {
            if matches!(letter, '?' | 'o') {
                name.push('.');
                name.push_str(&self.type_name(t));
            }
        }
        let ty = self.out.add_type(Ty::Func {
            ret,
            params: params.clone(),
            varargs: false,
        });
        let f = match self.ops.get(&(row.class, ty)) {
            Some(&f) => f,
            None => {
                let marks = list![Attribute::Kind(attribute::NO_UNWIND)];
                let f = self.declare(name, ret, params, marks);
                self.ops.insert((row.class, ty), f);
                f
            }
        };
        self.inst(ir::Op::Call(f), ret, &all, 0)
    }
    /// How the name of a function says one of its types.
    fn type_name(&self, t: TyId) -> Text {
        match self.out.ty(t) {
            Ty::Vector(n, t) => text!("v{n}{}", self.type_name(*t)),
            Ty::Struct { name, .. } => {
                let shape = name.as_str().strip_prefix("dx.types.LinAlgMatrix");
                text!("m{}", shape.unwrap_or_default())
            }
            t => super::ops::overload(t).map_or("", |o| o.1).into(),
        }
    }
    /// What the numbers of a vector are. Here it is an array, which has no scalar type itself.
    fn scalar_in(&mut self, t: TypeId) -> Scalar {
        let all = self.scalars(t);
        all.first().copied().unwrap_or(Scalar::F32)
    }
    pub fn fixed(&mut self, v: Val) -> Option<u32> {
        let v = self.leaf(v);
        self.out.as_int(v).map(|n| n as u32)
    }
    fn kind_of(&mut self, v: Val) -> Option<Component> {
        let k = self.fixed(v)?;
        Component::ALL.get(k as usize).copied()
    }
}

/// Whether numbers can be negative, as the operations want to know it.
pub fn has_sign(s: Scalar) -> bool {
    s.is_float() || s.is_signed()
}

/// The kind of numbers that a scalar is.
pub fn kind_for(s: Scalar) -> Option<Component> {
    let mut all = Component::ALL.iter().copied();
    all.find(|k| k.packed() == 1 && k.scalar() == s)
}
