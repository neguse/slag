//! Cooperative matrices, and the tensors in memory that they are parts of.

use super::emit::{Emitter, View};
use super::func::Body;
use super::memory::Access;
use super::names::{capability, op, storage_class};
use slag_base::{List, text};
use slag_ir::*;

/// Every address of a cooperative matrix is a multiple of this.
const ALIGN: u32 = 16;
/// The extension that devices know for everything beyond loads, stores and products.
const MORE: &str = "SPV_NV_cooperative_matrix2";

/// What the operands of a product say.
mod product {
    /// The elements of the first, second and third operand have a sign, one bit for each.
    pub const SIGNED: [u32; 3] = [1, 2, 4];
    pub const SIGNED_RESULT: u32 = 8;
    pub const SATURATING: u32 = 16;
}
fn usage(t: Type) -> Option<MatrixUse> {
    match t {
        Type::CoopMat { usage, .. } => Some(usage),
        _ => None,
    }
}
fn with_usage(mut t: Type, new: MatrixUse) -> Type {
    if let Type::CoopMat { usage, .. } = &mut t {
        *usage = new;
    }
    t
}

/// What follows the memory operands of a tensor.
mod tensor {
    pub const VIEW: u32 = 1;
    pub const DECODE: u32 = 2;
}

impl Emitter<'_> {
    /// The type of a cooperative matrix, a tensor layout or a tensor view.
    pub fn matrix_or_tensor_type(&mut self, t: Type) -> u32 {
        let words: List<u32> = match t {
            Type::CoopMat {
                scalar,
                rows,
                cols,
                usage,
                scope,
            } => {
                self.capability(capability::CooperativeMatrixKHR);
                match scalar {
                    Scalar::BFloat16 => {
                        self.capability(capability::BFloat16CooperativeMatrixKHR);
                    }
                    Scalar::E4M3 | Scalar::E5M2 => {
                        self.capability(capability::Float8CooperativeMatrixEXT);
                    }
                    _ => {}
                }
                let words = [
                    self.scalar(scalar),
                    self.scope(scope),
                    self.uint(rows),
                    self.uint(cols),
                    self.uint(usage as u32),
                ];
                return self.w.declare(op::TypeCooperativeMatrixKHR, None, &words);
            }
            Type::TensorLayout { dims, clamp } => {
                List::from([self.uint(dims.into()), self.uint(clamp as u32)])
            }
            Type::TensorView { dims, sized, order } => {
                let mut words = List::from([
                    self.uint(dims.into()),
                    self.number(Scalar::Bool, sized as u64),
                ]);
                words.extend(order.iter().take(dims.into()).map(|&d| self.uint(d.into())));
                words
            }
            _ => return self.internal(text!("a type that is no cooperative matrix or tensor")),
        };
        self.capability(capability::TensorAddressingNV);
        let code = match t {
            Type::TensorLayout { .. } => op::TypeTensorLayoutNV,
            _ => op::TypeTensorViewNV,
        };
        self.w.declare(code, None, &words)
    }
}

impl Body<'_, '_> {
    /// Instructions on cooperative matrices and tensors.
    pub fn matrix(&mut self, i: &Inst, args: &[Val]) {
        let result = i.results.first();
        let t = result.map_or(Type::Void, |v| self.e.m.ty(self.b.values[v]));
        let id = match i.op {
            Op::CoopMatLoad => {
                let Some((place, class)) = self.element(args[0], args[1], t) else {
                    return;
                };
                let Some(order) = self.order(args[3]) else {
                    return;
                };
                let mut words = List::from([place, order, self.id(args[2])]);
                words.append(&mut self.matrix_access(i, class, true));
                self.op(op::CooperativeMatrixLoadKHR, t, &words)
            }
            Op::CoopMatStore => {
                let of = self.type_of(args[4]);
                let Some((place, class)) = self.element(args[0], args[1], of) else {
                    return;
                };
                let Some(order) = self.order(args[3]) else {
                    return;
                };
                let mut words = List::from([place, self.id(args[4]), order, self.id(args[2])]);
                words.append(&mut self.matrix_access(i, class, false));
                return self.stmt(op::CooperativeMatrixStoreKHR, &words);
            }
            Op::CoopMatMulAdd => {
                let mut words = self.ids(args);
                let signed = |t: Type| t.scalar().is_some_and(Scalar::is_signed);
                let mut told = if i.data != 0 { product::SATURATING } else { 0 };
                for (&a, bit) in args.iter().zip(product::SIGNED) {
                    if signed(self.type_of(a)) {
                        told |= bit;
                    }
                }
                if signed(t) {
                    told |= product::SIGNED_RESULT;
                }
                if told != 0 {
                    words.push(told);
                }
                self.op(op::CooperativeMatrixMulAddKHR, t, &words)
            }
            Op::CoopMatLength => {
                let of = self.type_of(args[0]);
                let of = self.e.ty(of);
                self.op(op::CooperativeMatrixLengthKHR, t, &[of])
            }
            Op::CoopMatTranspose => {
                self.e
                    .capability(capability::CooperativeMatrixConversionsNV);
                let words = self.ids(args);
                self.op(op::CooperativeMatrixTransposeNV, t, &words)
            }
            Op::CoopMatReduce => {
                let Some(what) = self.const_int(args[1]) else {
                    return self.e.unsupported("a reduction that only the device knows");
                };
                self.more(capability::CooperativeMatrixReductionsEXT);
                let f = self.e.funcs[FuncId(i.data)].id;
                let words = [self.id(args[0]), what as u32, f];
                self.op(op::CooperativeMatrixReduceEXT, t, &words)
            }
            Op::CoopMatMap => {
                self.more(capability::CooperativeMatrixPerElementOperationsEXT);
                let mut words = self.ids(args);
                words.insert(1, self.e.funcs[FuncId(i.data)].id);
                self.op(op::CooperativeMatrixPerElementOpEXT, t, &words)
            }
            Op::TensorNew => {
                let code = match t {
                    Type::TensorLayout { .. } => op::CreateTensorLayoutNV,
                    _ => op::CreateTensorViewNV,
                };
                self.op(code, t, &[])
            }
            Op::TensorSet => {
                let is_layout = matches!(t, Type::TensorLayout { .. });
                let code = match (TensorPart::from_bits(i.data), is_layout) {
                    (TensorPart::Dimension, true) => op::TensorLayoutSetDimensionNV,
                    (TensorPart::Dimension, false) => op::TensorViewSetDimensionNV,
                    (TensorPart::Stride, true) => op::TensorLayoutSetStrideNV,
                    (TensorPart::Stride, false) => op::TensorViewSetStrideNV,
                    (TensorPart::Slice, _) => op::TensorLayoutSliceNV,
                    (TensorPart::ClampValue, _) => op::TensorLayoutSetClampValueNV,
                    (TensorPart::BlockSize, _) => op::TensorLayoutSetBlockSizeNV,
                    (TensorPart::Clip, _) => op::TensorViewSetClipNV,
                };
                let words = self.ids(args);
                self.op(code, t, &words)
            }
            Op::TensorLoad | Op::TensorDecode | Op::TensorStore => {
                let of = self.type_of(args[2]);
                let Some((place, class)) = self.tensor(args[0], args[1], of) else {
                    return;
                };
                let mut words = List::from([place, self.id(args[2]), self.id(args[3])]);
                let is_load = i.op != Op::TensorStore;
                words.append(&mut self.matrix_access(i, class, is_load));
                let (at, view) = (words.len(), args.get(4));
                words.push(0);
                if let Some(&view) = view {
                    words[at] |= tensor::VIEW;
                    words.push(self.id(view));
                }
                if i.op == Op::TensorDecode {
                    words[at] |= tensor::DECODE;
                    words.push(self.e.funcs[FuncId(i.data)].id);
                    self.e.capability(capability::CooperativeMatrixBlockLoadsNV);
                }
                if view.is_some() || i.op != Op::TensorDecode {
                    self.e
                        .capability(capability::CooperativeMatrixTensorAddressingNV);
                }
                if !is_load {
                    return self.stmt(op::CooperativeMatrixStoreTensorNV, &words);
                }
                self.op(op::CooperativeMatrixLoadTensorNV, t, &words)
            }
            _ => {
                let what = text!("the instruction {}", i.op.name());
                return self.e.unsupported(&what);
            }
        };
        self.set(i, 0, id);
    }
    /// A cooperative matrix as one that is for something else. Gives it with the type that it has then.
    ///
    /// Every conversion of the numbers can do this on the way, but only from or to a matrix that sums are for.
    pub fn convert_use(&mut self, v: u32, from: Type, to: Type) -> (u32, Type) {
        let (Some(a), Some(b)) = (usage(from), usage(to)) else {
            return (v, from);
        };
        if a == b {
            return (v, from);
        }
        if a != MatrixUse::Sum && b != MatrixUse::Sum {
            let (v, from) = self.convert_use(v, from, with_usage(from, MatrixUse::Sum));
            return self.convert_use(v, from, to);
        }
        if a == MatrixUse::Sum {
            self.e
                .capability(capability::CooperativeMatrixConversionsNV);
        } else {
            self.e
                .capability(capability::CooperativeMatrixConversionsEXT);
        }
        let new = with_usage(from, b);
        let v = self.op(op::CooperativeMatrixConvertUseEXT, new, &[v]);
        (v, new)
    }
    /// A capability that several extensions have.
    fn more(&mut self, c: u32) {
        self.e.w.capability_by(c, MORE);
    }
    /// The order of a matrix in memory, which SPIR-V numbers like the core library.
    fn order(&mut self, v: Val) -> Option<u32> {
        if self.const_int(v).is_none() {
            self.e
                .unsupported("a cooperative matrix whose order in memory is not a constant");
            return None;
        }
        Some(self.id(v))
    }
    fn matrix_access(&mut self, i: &Inst, class: u32, is_load: bool) -> List<u32> {
        let mut a = Access::of(i);
        // A tensor has something else in the data.
        if !matches!(i.op, Op::CoopMatLoad | Op::CoopMatStore) {
            a.told = MemoryUse::default();
        }
        a.told.align.get_or_insert(ALIGN);
        self.told_access(class, a, is_load)
    }

    /// A pointer to an element of a place, and the class of the memory. A raw buffer holds the numbers of the matrix `of`.
    fn element(&mut self, v: Val, index: Val, of: Type) -> Option<(u32, u32)> {
        let zero = self.e.int(0);
        let index = self.index(index);
        let (elem, place) = match self.type_of(v) {
            Type::Ptr {
                to,
                space: Space::Device,
            } => {
                self.check_element(to)?;
                let class = storage_class::PhysicalStorageBuffer;
                let base = self.place(v);
                let base = self.pointer(&base);
                let ty = self.e.device_pointer(to);
                let p = self.op_as(op::PtrAccessChain, ty, &[base, index]);
                return Some((p, class));
            }
            Type::Ptr { to, .. } => {
                let mut p = self.place(v);
                let elem = match self.e.m.ty(to) {
                    Type::Array { elem, .. } => {
                        p.path.push(index);
                        elem
                    }
                    _ => to,
                };
                (elem, p)
            }
            Type::StructuredBuffer { elem, rules, .. } => {
                self.check_element(elem)?;
                let h = self.handle(v)?;
                let p = self.contents(&h, &[zero, index]);
                // The distance of the lines counts elements, which can be farther apart than their size says.
                let stride = self.e.stride(elem, rules);
                let to = self.e.type_id(elem);
                let ty = self.e.stepping_pointer(p.class, to, stride);
                let id = self.chain_as(ty, p.base, &p.path, h.nonuniform);
                return Some((id, p.class));
            }
            _ => {
                let h = self.handle(v)?;
                let elem = Type::Scalar(of.scalar()?);
                let is_words = elem == Type::Scalar(Scalar::U32);
                let view = (!is_words).then_some(View::Elements(elem));
                let p = self.inside(&h, view, TypeId(0), &[zero, index]);
                let ty = self.e.ty(elem);
                let id = self.chain(p.base, p.class, ty, &p.path, h.nonuniform);
                return Some((id, p.class));
            }
        };
        self.check_element(elem)?;
        let ty = self.e.type_id(elem);
        let id = self.chain(place.base, place.class, ty, &place.path, false);
        Some((id, place.class))
    }
    /// A pointer to the start of a tensor, and the class of the memory.
    fn tensor(&mut self, v: Val, index: Val, of: Type) -> Option<(u32, u32)> {
        let Type::Ptr {
            space: Space::Device,
            ..
        } = self.type_of(v)
        else {
            return self.element(v, index, of);
        };
        // An address can point to anything, or to nothing that has a type. The layout says where the numbers are.
        let class = storage_class::PhysicalStorageBuffer;
        let word = self.e.scalar(Scalar::U32);
        let words = self.e.array(word, 0, 4);
        let ty = self.e.pointer(class, words);
        let address = self.place(v);
        let address = self.pointer(&address);
        Some((self.op_as(op::Bitcast, ty, &[address]), class))
    }
    /// Only a pointer to a number or a vector can say where a matrix is.
    fn check_element(&mut self, t: TypeId) -> Option<()> {
        let fits = self.e.m.ty(t).width().is_some();
        if !fits {
            self.e
                .unsupported("a cooperative matrix among elements that are no numbers or vectors");
        }
        fits.then_some(())
    }
}
