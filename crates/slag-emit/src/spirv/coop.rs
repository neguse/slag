//! Cooperative vectors in memory, and their products with matrices there.

use super::func::Body;
use super::memory::Access;
use super::names::{capability, op, storage_class};
use slag_base::{List, text};
use slag_ir::coop::{mul, outer};
use slag_ir::*;

/// Every address of a cooperative vector is a multiple of this.
const ALIGN: u32 = 16;
/// Behind a product, one bit says that the elements of the input have a sign, another says it of the result.
const SIGNED_INPUT: u32 = 2;
const SIGNED_RESULT: u32 = 8;

impl Body<'_, '_> {
    /// Instructions on cooperative vectors and memory.
    pub fn cooperative(&mut self, i: &Inst, args: &[Val]) {
        match i.op {
            Op::CoopLoad => {
                let Some((place, class)) = self.numbers(args[0]) else {
                    return;
                };
                let t = self.e.m.ty(self.b.values[i.results.at(0)]);
                let mut words = List::from([place, self.id(args[1])]);
                words.append(&mut self.cooperative_access(i, class, true));
                let id = self.op(op::CooperativeVectorLoadNV, t, &words);
                self.set(i, 0, id);
            }
            Op::CoopStore => {
                let Some((place, class)) = self.numbers(args[0]) else {
                    return;
                };
                let mut words = List::from([place, self.id(args[1]), self.id(args[2])]);
                words.append(&mut self.cooperative_access(i, class, false));
                self.stmt(op::CooperativeVectorStoreNV, &words);
            }
            Op::CoopMul => self.matrix_product(i, args),
            Op::CoopOuter => {
                let (Some((matrix, _)), Some(kind), Some(order)) = (
                    self.numbers(args[0]),
                    self.component(args[outer::KIND]),
                    self.fixed(args[outer::ORDER]),
                ) else {
                    return;
                };
                self.e.capability(capability::CooperativeVectorTrainingNV);
                let words = [
                    matrix,
                    self.id(args[1]),
                    self.id(args[2]),
                    self.id(args[3]),
                    order,
                    kind,
                    self.id(args[outer::STRIDE]),
                ];
                self.stmt(op::CooperativeVectorOuterProductAccumulateNV, &words);
            }
            _ => {
                let Some((place, _)) = self.numbers(args[0]) else {
                    return;
                };
                self.e.capability(capability::CooperativeVectorTrainingNV);
                let words = [place, self.id(args[1]), self.id(args[2])];
                self.stmt(op::CooperativeVectorReduceSumAccumulateNV, &words);
            }
        }
    }
    fn matrix_product(&mut self, i: &Inst, args: &[Val]) {
        let (Some((matrix, _)), Some(input_kind), Some(kind), Some(columns), Some(order)) = (
            self.numbers(args[mul::MATRIX]),
            self.component(args[mul::INPUT_KIND]),
            self.component(args[mul::MATRIX_KIND]),
            self.fixed(args[mul::COLUMNS]),
            self.fixed(args[mul::ORDER]),
        ) else {
            return;
        };
        let result = self.e.m.ty(self.b.values[i.results.at(0)]);
        let Type::CoopVec { len: rows, .. } = result else {
            return;
        };
        let mut words = List::from([
            self.id(args[mul::INPUT]),
            input_kind,
            matrix,
            self.id(args[mul::MATRIX + 1]),
            kind,
        ]);
        let mut code = op::CooperativeVectorMatrixMulNV;
        if let Some(&bias) = args.get(mul::BIAS) {
            let (Some((bias, _)), Some(kind)) =
                (self.numbers(bias), self.component(args[mul::BIAS_KIND]))
            else {
                return;
            };
            words.extend_from_slice(&[bias, self.id(args[mul::BIAS + 1]), kind]);
            code = op::CooperativeVectorMatrixMulAddNV;
        }
        words.push(self.e.uint(rows));
        words.push(columns);
        words.push(order);
        let Some(transposed) = self.fixed(args[mul::TRANSPOSED]) else {
            return;
        };
        words.push(transposed);
        words.push(self.id(args[mul::STRIDE]));
        let signed = |t: Type| t.scalar().is_some_and(Scalar::is_signed);
        let mut signs = 0;
        if signed(self.type_of(args[mul::INPUT])) {
            signs |= SIGNED_INPUT;
        }
        if signed(result) {
            signs |= SIGNED_RESULT;
        }
        if signs != 0 {
            words.push(signs);
        }
        let id = self.op(code, result, &words);
        self.set(i, 0, id);
    }

    /// The numbers of a place, as a pointer to an array, and the class of the memory.
    fn numbers(&mut self, v: Val) -> Option<(u32, u32)> {
        let (elem, rules) = match self.type_of(v) {
            Type::Ptr {
                to,
                space: Space::Device,
            } => {
                let class = storage_class::PhysicalStorageBuffer;
                let stride = self.e.stride(to, Rules::Scalar);
                let elem = self.e.type_id(to);
                let array = self.e.array(elem, 0, stride);
                let ty = self.e.pointer(class, array);
                let address = self.place(v);
                let address = self.pointer(&address);
                return Some((self.op_as(op::Bitcast, ty, &[address]), class));
            }
            Type::Ptr { .. } => {
                let place = self.place(v);
                return Some((self.pointer(&place), place.class));
            }
            Type::StructuredBuffer { elem, rules, .. } => (Some(elem), rules),
            _ => (None, Rules::Std430),
        };
        let h = self.handle(v)?;
        let zero = self.e.int(0);
        let place = self.contents(&h, &[zero]);
        let (elem, stride) = match elem {
            Some(t) => (self.e.type_id(t), self.e.stride(t, rules)),
            None => (self.e.scalar(Scalar::U32), 4),
        };
        let array = self.e.array(elem, 0, stride);
        let p = self.chain(place.base, place.class, array, &place.path, h.nonuniform);
        Some((p, place.class))
    }
    /// What a load or store says about the memory, which it always does.
    fn cooperative_access(&mut self, i: &Inst, class: u32, is_load: bool) -> List<u32> {
        let mut a = Access::of(i);
        if class == storage_class::PhysicalStorageBuffer {
            a.told.align.get_or_insert(ALIGN);
        }
        let mut words = self.told_access(class, a, is_load);
        if words.is_empty() {
            words.push(0);
        }
        words
    }

    /// The id of an operand that has to be a constant.
    fn fixed(&mut self, v: Val) -> Option<u32> {
        if self.const_of(v).is_none() {
            self.e.unsupported(
                "a matrix whose layout, number of columns or transposition is not a constant",
            );
            return None;
        }
        Some(self.id(v))
    }
    /// The id of the number that SPIR-V gives to a kind of numbers.
    fn component(&mut self, v: Val) -> Option<u32> {
        let Some(n) = self.const_int(v) else {
            self.e.unsupported(
                "a cooperative vector or matrix whose component type is not a constant",
            );
            return None;
        };
        let Some(&kind) = Component::ALL.get(n as usize) else {
            self.e.unsupported(&text!(
                "the component type {n} of a cooperative vector or matrix"
            ));
            return None;
        };
        Some(self.e.int(match kind {
            Component::F16 => 0,
            Component::F32 => 1,
            Component::F64 => 2,
            Component::I8 => 3,
            Component::I16 => 4,
            Component::I32 => 5,
            Component::I64 => 6,
            Component::U8 => 7,
            Component::U16 => 8,
            Component::U32 => 9,
            Component::U64 => 10,
            Component::PackedI8 => 1_000_491_000,
            Component::PackedU8 => 1_000_491_001,
            Component::E4M3 => 1_000_491_002,
            Component::E5M2 => 1_000_491_003,
        }))
    }
}
