//! Resources from the two heaps of descriptors that the host binds as a whole.
//!
//! A number picks a descriptor, and only the program knows which type it has.
//! So the heaps are variables without a type, and each type sees them as an array of its own descriptors.
//! Every thread may take another descriptor, which these accesses allow without saying so.

use super::emit::{Emitter, Slot, View};
use super::func::{Body, Handle};
use super::names::{built_in, capability, decoration, op, storage_class};
use super::types::Marked;
use slag_base::{Diag, text};
use slag_ir::*;

/// How far apart the descriptors in a heap are.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum HeapStride {
    /// As far as a descriptor is large. Only the device knows the sizes, and they can differ between types.
    #[default]
    Size,
    /// As far as the larger one of the descriptors of images and buffers, so that one number means the same place for both.
    Largest,
    /// A number of bytes. The host has asked the device whether it is enough.
    Bytes(u32),
}

/// The strides of the two heaps of `SPV_EXT_descriptor_heap`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct HeapStrides {
    pub resource: HeapStride,
    /// Samplers all have the same size, so `Largest` is that one.
    pub sampler: HeapStride,
}

/// What has been declared for the heaps.
#[derive(Default)]
pub struct Heaps {
    /// The variable for resources and the one for samplers.
    variables: [Option<u32>; 2],
    /// The larger one of the sizes of an image and of a buffer.
    largest: Option<u32>,
}

impl Emitter<'_> {
    /// Whether the elements of a global come from a heap of the device. All other arrays have a binding.
    pub fn is_native_heap(&self, g: GlobalId) -> bool {
        let g = &self.m.globals[g];
        g.kind == GlobalKind::Heap && g.bindings.is_empty()
    }
    /// The descriptors of one type. `ty` is the type of the resource, or of the memory of a buffer, whose storage class is `class`.
    pub fn heap(&mut self, t: Type, class: u32, ty: u32) -> Slot {
        // Entry points have to name these variables, which they can do only since this version.
        self.need((1, 4), "a descriptor heap");
        self.capability(capability::UntypedPointersKHR);
        self.capability(capability::DescriptorHeapEXT);
        let is_sampler = matches!(t, Type::Sampler { .. });
        let id = match self.heaps.variables[is_sampler as usize] {
            Some(id) => id,
            None => self.heap_variable(is_sampler),
        };
        // The heap has the descriptor of a buffer and not its memory.
        let elem = match class {
            storage_class::UniformConstant => ty,
            _ => self.w.declare(op::TypeBufferEXT, None, &[class]),
        };
        let array = self.marked(Marked::Descriptors(elem), |e| {
            // The array has to follow the number that its decoration names.
            let stride = match t {
                Type::AccelerationStructure => Err(e.address_stride()),
                _ => e.heap_stride(elem, is_sampler),
            };
            let array = e.w.declare_new(op::TypeRuntimeArray, None, &[elem]);
            match stride {
                Ok(id) => e.w.decorate_id(array, decoration::ArrayStrideIdEXT, id),
                Err(n) => e.w.decorate(array, decoration::ArrayStride, &[n]),
            }
            array
        });
        Slot::Heap { id, array, class }
    }
    fn heap_variable(&mut self, is_sampler: bool) -> u32 {
        let class = storage_class::UniformConstant;
        let ptr = Some(self.untyped_pointer(class));
        let id = self.w.declare_new(op::UntypedVariableKHR, ptr, &[class]);
        let (name, meaning) = match is_sampler {
            true => ("slang_samplerHeap", built_in::SamplerHeapEXT),
            false => ("slang_resourceHeap", built_in::ResourceHeapEXT),
        };
        self.w.name(id, name);
        self.w.decorate(id, decoration::BuiltIn, &[meaning]);
        self.heaps.variables[is_sampler as usize] = Some(id);
        id
    }
    pub fn untyped_pointer(&mut self, class: u32) -> u32 {
        self.w.declare(op::TypeUntypedPointerKHR, None, &[class])
    }
    /// How far apart the descriptors of an array are: a constant of the module, or a number.
    fn heap_stride(&mut self, elem: u32, is_sampler: bool) -> Result<u32, u32> {
        let strides = self.options.heap_strides;
        match (strides.resource, strides.sampler) {
            (_, HeapStride::Bytes(n)) if is_sampler => Err(n),
            (HeapStride::Bytes(n), _) if !is_sampler => Err(n),
            (HeapStride::Largest, _) if !is_sampler => Ok(self.largest_descriptor()),
            _ => Ok(self.descriptor_size(elem)),
        }
    }
    /// How far apart acceleration structures are, whose descriptors are addresses on every device.
    fn address_stride(&mut self) -> u32 {
        const SIZE: u32 = 8;
        match self.options.heap_strides.resource {
            HeapStride::Bytes(n) if n < SIZE => {
                let what = text!(
                    "the stride of {n} bytes of the resource heap is too small for an acceleration structure"
                );
                let d = Diag::error(57005, self.span(), what)
                    .here("this shader takes an acceleration structure from the heap")
                    .help(text!("use a stride of at least {SIZE} bytes"));
                self.report(d);
                SIZE
            }
            HeapStride::Bytes(n) => n,
            _ => SIZE,
        }
    }
    fn descriptor_size(&mut self, ty: u32) -> u32 {
        let uint = self.scalar(Scalar::U32);
        self.w.declare(op::ConstantSizeOfEXT, Some(uint), &[ty])
    }
    /// What the stride is when images and buffers share the numbers of one heap, whichever of them the shader uses.
    fn largest_descriptor(&mut self) -> u32 {
        if let Some(id) = self.heaps.largest {
            return id;
        }
        let float = self.scalar(Scalar::F32);
        // Any image and any buffer will do.
        let image = self
            .w
            .declare(op::TypeImage, None, &[float, 1, 2, 0, 0, 1, 0]);
        let buffer = self
            .w
            .declare(op::TypeBufferEXT, None, &[storage_class::Uniform]);
        let (image, buffer) = (self.descriptor_size(image), self.descriptor_size(buffer));
        let (bool, uint) = (self.scalar(Scalar::Bool), self.scalar(Scalar::U32));
        let words = [op::UGreaterThan as u32, image, buffer];
        let is_larger = self.w.declare(op::SpecConstantOp, Some(bool), &words);
        let words = [op::Select as u32, is_larger, image, buffer];
        let id = self.w.declare(op::SpecConstantOp, Some(uint), &words);
        self.heaps.largest = Some(id);
        id
    }
}

impl Body<'_, '_> {
    /// The address of the descriptor that a handle names in a heap.
    ///
    /// `None` when the resource has a variable of its own.
    pub fn descriptor(&mut self, h: &Handle) -> Option<u32> {
        // Asking for the slot would declare a variable that only some views of a buffer need.
        if !self.e.is_native_heap(h.global) {
            return None;
        }
        let stages = self.e.funcs[self.f].stages;
        let Slot::Heap { id, array, .. } = self.e.slot(h.global, stages) else {
            return None;
        };
        self.touch(id, storage_class::UniformConstant);
        let ty = self.e.untyped_pointer(storage_class::UniformConstant);
        let mut words = slag_base::List::from([array, id]);
        words.extend_from_slice(&h.path);
        Some(self.op_as(op::UntypedAccessChainKHR, ty, &words))
    }
    /// The memory of a buffer whose descriptor is in a heap, with its storage class.
    pub fn buffer_in_heap(&mut self, h: &Handle, view: Option<View>) -> Option<(u32, u32)> {
        let descriptor = self.descriptor(h)?;
        let stages = self.e.funcs[self.f].stages;
        let Slot::Heap { class, .. } = self.e.slot(h.global, stages) else {
            return None;
        };
        let ty = match view {
            None => self.e.bound_type(h.global),
            Some(View::Elements(t)) => self.e.elements_type(h.global, t),
            Some(View::Counter) => {
                self.e
                    .unsupported("the counter of a buffer in the descriptor heap in SPIR-V");
                return Some((0, class));
            }
        };
        let ptr = self.e.pointer(class, ty);
        let id = self.op_as(op::BufferPointerEXT, ptr, &[descriptor]);
        let (t, _) = self.e.resource(self.e.m.globals[h.global].ty);
        if let Type::StructuredBuffer { access, .. } | Type::ByteBuffer { access } = t {
            self.e.limit_access(id, access);
        }
        Some((id, class))
    }
}
