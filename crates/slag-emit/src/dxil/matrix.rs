//! Cooperative matrices, which the threads of a wave or a group have together.
//!
//! No instruction changes a matrix. One that sets a number gives another matrix.

use super::emit::Emitter;
use super::ir::{TyId, Value};
use super::linalg::{Owner, Shape, Use, has_sign, kind_for};
use super::table::op;
use slag_base::list;
use slag_ir::*;

impl Emitter<'_> {
    /// Whether an instruction calculates a cooperative matrix from numbers, or touches a number of one.
    pub fn is_matrix(&self, i: &Inst, args: &[Val]) -> bool {
        let of = match i.op {
            // The array around a matrix is like any other.
            Op::Elem | Op::WithElem => Some(self.ty(args[0])),
            _ => i.results.first().map(|r| self.m.ty(self.b.values[r])),
        };
        matches!(of, Some(Type::CoopMat { .. }))
    }
    /// The type of a matrix that several threads have.
    pub fn shared_matrix_type(&mut self, t: TypeId) -> TyId {
        let Type::CoopMat {
            scalar,
            rows,
            cols,
            usage,
            scope,
        } = self.m.ty(t)
        else {
            return self.t.void;
        };
        let Some(kind) = kind_for(scalar) else {
            self.unsupported("a cooperative matrix of such numbers in DXIL");
            return self.t.void;
        };
        self.matrix_type(Shape {
            kind,
            rows,
            columns: cols,
            used: match usage {
                MatrixUse::Left => Use::Left,
                MatrixUse::Right => Use::Right,
                MatrixUse::Sum => Use::Sum,
            },
            owner: match scope {
                Scope::Workgroup => Owner::Group,
                _ => Owner::Wave,
            },
        })
    }
    /// A matrix with the same number everywhere.
    fn filled_matrix(&mut self, ty: TyId, x: Value) -> Value {
        let shape = self.matrices.get(&ty);
        let is_signed = shape.is_none_or(|s| has_sign(s.kind.scalar()));
        let is_signed = self.bit(is_signed);
        self.linalg(op::LIN_ALG_FILL_MATRIX, ty, &[is_signed, x])
    }
    /// A value of any type that nobody has set. Operations refuse a matrix without numbers, so it has zeros.
    pub fn unset(&mut self, ty: TyId) -> Value {
        match self.matrices.get(&ty) {
            Some(s) => {
                let zero = self.scalar(s.kind.scalar(), 0);
                self.filled_matrix(ty, zero)
            }
            None => self.undef(ty),
        }
    }
    /// Instructions on whole matrices.
    pub fn matrix(&mut self, i: &Inst, args: &[Val]) {
        let of = match i.results.first() {
            Some(r) => self.leaf_types(self.b.values[r]),
            None => list![self.t.void],
        };
        let Some(&ty) = of.first() else { return };
        let v = match i.op {
            Op::Splat => {
                let x = self.leaf(args[0]);
                self.filled_matrix(ty, x)
            }
            Op::Cast => {
                let (m, turned) = (self.leaf(args[0]), self.bit(false));
                self.linalg(op::LIN_ALG_COPY_CONVERT_MATRIX, ty, &[m, turned])
            }
            Op::Elem => {
                let given = [self.leaf(args[0]), self.index(args[1])];
                self.linalg(op::LIN_ALG_MATRIX_GET_ELEMENT, ty, &given)
            }
            Op::WithElem => {
                let given = [self.leaf(args[0]), self.index(args[1]), self.leaf(args[2])];
                self.linalg(op::LIN_ALG_MATRIX_SET_ELEMENT, ty, &given)
            }
            Op::CoopMatLength => {
                let m = self.leaf(args[0]);
                self.linalg(op::LIN_ALG_MATRIX_LENGTH, ty, &[m])
            }
            Op::CoopMatMulAdd => {
                let given = [0, 1, 2].map(|k| self.leaf(args[k]));
                self.linalg(op::LIN_ALG_MATRIX_MULTIPLY_ACCUMULATE, ty, &given)
            }
            _ => return self.move_matrix(i, args, ty),
        };
        self.give(i, &[v]);
    }
    /// Loads or stores a matrix.
    fn move_matrix(&mut self, i: &Inst, args: &[Val], ty: TyId) {
        let is_load = i.op == Op::CoopMatLoad;
        let matrix = (!is_load).then(|| self.leaf(args[4]));
        let whole = match i.results.first() {
            Some(r) => self.m.ty(self.b.values[r]),
            None => self.ty(args[4]),
        };
        let Some(order) = self.fixed(args[3]) else {
            self.unsupported("a cooperative matrix whose order in memory is not a constant");
            return;
        };
        let order = self.int(order);
        let [element, stride] = [1, 2].map(|k| self.index(args[k]));
        let mut given = list![];
        given.extend(matrix);
        let op = if self.ty(args[0]).is_resource() {
            let Some(buffer) = self.handle_of(args.first()) else {
                return;
            };
            let Type::CoopMat {
                scalar, rows, cols, ..
            } = whole
            else {
                return;
            };
            let size = scalar.bits() / 8;
            let bytes = self.int(size);
            let [at, stride] =
                [element, stride].map(|n| self.bin(super::ir::Binary::Mul, n, bytes));
            let align = coop::alignment(self.out.as_int(at), rows, cols, size);
            let align = self.int(align);
            given.extend([buffer.value, at, stride, order, align]);
            match is_load {
                true => op::LIN_ALG_MATRIX_LOAD_FROM_DESCRIPTOR,
                false => op::LIN_ALG_MATRIX_STORE_TO_DESCRIPTOR,
            }
        } else {
            let Some(first) = self.first_address(args[0]) else {
                self.unsupported("a cooperative matrix in such memory in DXIL");
                return;
            };
            given.extend([first, element, stride, order]);
            match is_load {
                true => op::LIN_ALG_MATRIX_LOAD_FROM_MEMORY,
                false => op::LIN_ALG_MATRIX_STORE_TO_MEMORY,
            }
        };
        let v = self.linalg(op, ty, &given);
        if is_load {
            self.give(i, &[v]);
        }
    }
}
