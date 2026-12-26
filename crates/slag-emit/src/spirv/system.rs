//! Values that stages exchange with each other and with the hardware.

use super::emit::{Emitter, Slot};
use super::names::{built_in, capability, decoration, op, storage_class};
use super::types::vector;
use slag_base::{List, text};
use slag_ir::*;

/// The type that Vulkan prescribes for a built-in variable.
#[derive(Clone, Copy)]
enum Form {
    /// So many floats.
    Floats(u32),
    /// So many 32-bit integers, whose sign is free.
    Ints(u32),
    Bool,
    /// An array of 32-bit numbers with a length that Vulkan prescribes.
    Array(Scalar, u32),
    /// An array of floats that is as long as the shader has it.
    Distances,
}

struct BuiltIn {
    number: u32,
    form: Form,
    needs: Option<u32>,
}

/// What a variable for a value of the hardware says beside its number.
/// Entry points share the variable only when they agree on this.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Words {
    pub flat: bool,
    pub per_patch: bool,
    pub per_primitive: bool,
    pub invariant: bool,
}

/// The number, the storage class, the type and what else a variable for a value of the hardware says.
pub type BuiltInKey = (u32, u32, u32, Words);

impl Emitter<'_> {
    /// Whether one of the stages, given as bits, is this one.
    fn is_in(stages: u32, stage: Stage) -> bool {
        stages >> stage as u32 & 1 != 0
    }
    /// The global of a value that comes from the stage before, or goes to the stage after.
    pub fn varying(&mut self, id: GlobalId, stages: u32) -> Slot {
        let g = &self.m.globals[id];
        let output = g.kind == GlobalKind::Output;
        let class = if output {
            storage_class::Output
        } else {
            storage_class::Input
        };
        let io = g.io.unwrap_or_default();
        let name = self.names.get(g.name);
        if let Some(s) = io.system.filter(|&s| s != System::Target) {
            return self.system(s, self.m.ty(g.ty), output, io, stages);
        }
        let location = match (io.location, io.system) {
            (Some(l), _) => l,
            (None, Some(_)) => io.index,
            _ => {
                let id = self.internal(text!("the varying '{name}' has no location"));
                return Slot::Constant(id);
            }
        };
        if self.has_bool(g.ty) {
            let id = self.internal(text!("the varying '{name}' has the type bool"));
            return Slot::Constant(id);
        }
        self.small_storage(g.ty, class, super::types::Content::Part);
        let ty = self.type_id(g.ty);
        let id = self.new_variable(class, ty, None, name);
        self.w.decorate(id, decoration::Location, &[location]);
        if io.second {
            self.w.decorate(id, decoration::Index, &[1]);
        }
        if io.invariant && output {
            self.w.decorate(id, decoration::Invariant, &[]);
        }
        // The value does not exist once for each vertex.
        if io.interp.per_patch {
            self.w.decorate(id, decoration::Patch, &[]);
        }
        if io.interp.per_primitive {
            self.w.decorate(id, decoration::PerPrimitiveEXT, &[]);
        }
        // The hardware interpolates only between the vertices and the pixels.
        let fragment = Self::is_in(stages, Stage::Fragment);
        let first = Self::is_in(stages, Stage::Vertex) && !output;
        if !(fragment && output || first || Self::is_in(stages, Stage::Compute)) {
            let whole = self.flat_type(g.ty);
            self.interpolation(id, io.interp, whole && fragment);
        }
        Slot::Variable { id, class }
    }
    fn interpolation(&mut self, id: u32, i: Interp, flat: bool) {
        if i.per_vertex {
            self.capability(capability::FragmentBarycentricKHR);
            self.w.decorate(id, decoration::PerVertexKHR, &[]);
            return;
        }
        if i.flat || flat {
            self.w.decorate(id, decoration::Flat, &[]);
            return;
        }
        if i.no_perspective {
            self.w.decorate(id, decoration::NoPerspective, &[]);
        }
        if i.sample {
            self.capability(capability::SampleRateShading);
            self.w.decorate(id, decoration::Sample, &[]);
        } else if i.centroid {
            self.w.decorate(id, decoration::Centroid, &[]);
        }
    }
    fn leaves(&self, t: TypeId, test: impl Fn(Scalar) -> bool) -> bool {
        let mut open = List::from([t]);
        while let Some(t) = open.pop() {
            match self.m.ty(t) {
                Type::Array { elem, .. }
                | Type::LateArray { elem, .. }
                | Type::RuntimeArray { elem, .. } => open.push(elem),
                Type::Struct(s) => open.extend(self.m.structs[s].fields.iter().map(|f| f.ty)),
                t if t.scalar().is_some_and(&test) => return true,
                _ => {}
            }
        }
        false
    }
    fn has_bool(&self, t: TypeId) -> bool {
        self.leaves(t, |s| s == Scalar::Bool)
    }
    /// Whether the type has numbers that cannot be interpolated.
    fn flat_type(&self, t: TypeId) -> bool {
        self.leaves(t, |s| s.is_int() || s == Scalar::F64)
    }

    /// The place of a value that the hardware defines. `t` is the type that the shader gives it.
    pub fn system(&mut self, s: System, t: Type, output: bool, io: Io, stages: u32) -> Slot {
        let class = if output {
            storage_class::Output
        } else {
            storage_class::Input
        };
        // The vertices of a primitive arrive as an array of the values of one vertex.
        let mut lengths = List::new();
        let mut each = t;
        let own_array = matches!(
            s,
            System::TessFactor
                | System::InsideTessFactor
                | System::ClipDistance
                | System::CullDistance
        );
        while let Type::Array { elem, len, .. } = each
            && !own_array
        {
            lengths.push(len);
            each = self.m.ty(elem);
        }
        let mut b = self.built_in(s, stages, output, io.interp);
        if s == System::PrimitiveIndices {
            let n = each.width().unwrap_or(3);
            // Their numbers follow each other.
            b.number = built_in::PrimitivePointIndicesEXT + n - 1;
            b.form = Form::Ints(n);
        }
        if let Some(c) = b.needs {
            self.capability(c);
        }
        let given = each.scalar();
        let int = match given {
            Some(s @ (Scalar::I32 | Scalar::U32)) => s,
            _ => Scalar::U32,
        };
        // Vulkan wants the word at every integer that a fragment shader gets, and forbids it at the inputs of a vertex shader.
        let flat = !output && Self::is_in(stages, Stage::Fragment);
        let words = |is_int: bool| Words {
            flat: flat && is_int,
            per_patch: io.interp.per_patch,
            per_primitive: io.interp.per_primitive,
            invariant: io.invariant && output,
        };
        let want = match b.form {
            Form::Floats(n) => vector(Scalar::F32, n),
            Form::Ints(n) if !output && lengths.is_empty() => {
                self.sign_in_use(b.number, int, n, words(true))
            }
            Form::Ints(n) => vector(int, n),
            Form::Bool => Type::Scalar(Scalar::Bool),
            Form::Array(..) if !lengths.is_empty() => {
                self.unsupported(format_args!("an array for {} in SPIR-V", s.name()));
                return Slot::Constant(0);
            }
            Form::Array(e, len) => {
                let e = if e.is_int() { int } else { e };
                let elem = self.scalar(e);
                let ty = self.array(elem, len, 0);
                let id = self.built_in_variable(b.number, class, ty, words(e.is_int()));
                return match t {
                    Type::Array { elem, len: n, .. }
                        if n == len && self.m.ty(elem) == Type::Scalar(e) =>
                    {
                        Slot::Variable { id, class }
                    }
                    Type::Scalar(have) if have == e => Slot::First { id, class },
                    _ => {
                        let what = text!("{} has a type that Vulkan does not allow", s.name());
                        Slot::Constant(self.internal(what))
                    }
                };
            }
            Form::Distances => {
                let mut one = t;
                while let Type::Array { elem, .. } = one {
                    one = self.m.ty(elem);
                }
                if one != Type::Scalar(Scalar::F32) || one == t {
                    let what = text!("{} is not an array of floats", s.name());
                    return Slot::Constant(self.internal(what));
                }
                let ty = self.ty(t);
                let id = self.built_in_variable(b.number, class, ty, words(false));
                return Slot::Variable { id, class };
            }
        };
        let ty = self.ty(want);
        let ty = lengths.iter().rev().fold(ty, |ty, &n| self.array(ty, n, 0));
        let is_int = matches!(b.form, Form::Ints(_));
        let id = self.built_in_variable(b.number, class, ty, words(is_int));
        match s {
            // Vulkan counts from the base of the draw call, Direct3D from zero.
            System::VertexId | System::InstanceId => {
                let start = if s == System::VertexId {
                    built_in::BaseVertex
                } else {
                    built_in::BaseInstance
                };
                self.capability(capability::DrawParameters);
                Slot::Difference {
                    id,
                    start: self.built_in_variable(start, class, ty, Words::default()),
                    ty: want,
                }
            }
            System::QuadLaneIndex => Slot::LowBits { id, ty: want },
            _ if each == want => Slot::Variable { id, class },
            _ if output || !lengths.is_empty() || each.width().is_none() => Slot::Constant(
                self.internal(text!("{} has a type that Vulkan does not allow", s.name())),
            ),
            _ => Slot::Convert { id, ty: want },
        }
    }
    /// The type of an integer built-in: the wanted one, unless its variable has the other sign already.
    ///
    /// An entry point may not list two input variables for one built-in.
    fn sign_in_use(&mut self, number: u32, s: Scalar, n: u32, words: Words) -> Type {
        let other = if s == Scalar::I32 {
            Scalar::U32
        } else {
            Scalar::I32
        };
        let t = vector(other, n);
        // Asking must not declare the other type, because the module may have no use for it.
        let key = self
            .types
            .get(&t)
            .map(|&t| (number, storage_class::Input, t, words));
        if key.is_some_and(|k| self.built_ins.contains_key(&k)) {
            t
        } else {
            vector(s, n)
        }
    }
    pub fn built_in_variable(&mut self, number: u32, class: u32, ty: u32, words: Words) -> u32 {
        let key = (number, class, ty, words);
        if let Some(&id) = self.built_ins.get(&key) {
            return id;
        }
        let ptr = Some(self.pointer(class, ty));
        let id = self.w.declare_new(op::Variable, ptr, &[class]);
        self.w.decorate(id, decoration::BuiltIn, &[number]);
        self.mark_volatile(id, number);
        let all = [
            (words.flat, decoration::Flat),
            (words.per_patch, decoration::Patch),
            (words.per_primitive, decoration::PerPrimitiveEXT),
            (words.invariant, decoration::Invariant),
        ];
        for (_, word) in all.iter().filter(|w| w.0) {
            self.w.decorate(id, *word, &[]);
        }
        self.built_ins.insert(key, id);
        id
    }
    fn built_in(&mut self, s: System, stages: u32, output: bool, interp: Interp) -> BuiltIn {
        use Form::*;
        let fragment = Self::is_in(stages, Stage::Fragment);
        let geometry = Self::is_in(stages, Stage::Geometry);
        let patches = Self::is_in(stages, Stage::Hull) || Self::is_in(stages, Stage::Domain);
        // Stages before rasterization other than the geometry shader choose layers and viewports only with an addition.
        let routing = |e: &Self, core: u32| {
            if fragment || geometry {
                None
            } else if e.w.prefers((1, 5)) {
                Some(core)
            } else {
                Some(capability::ShaderViewportIndexLayerEXT)
            }
        };
        let (number, form, needs) = match s {
            System::Position if fragment => (built_in::FragCoord, Floats(4), None),
            System::Position => (built_in::Position, Floats(4), None),
            System::Target | System::Depth => (built_in::FragDepth, Floats(1), None),
            System::DepthGreaterEqual | System::DepthLessEqual => {
                (built_in::FragDepth, Floats(1), None)
            }
            System::Coverage => (built_in::SampleMask, Array(Scalar::U32, 1), None),
            System::InnerCoverage => (
                built_in::FullyCoveredEXT,
                Bool,
                Some(capability::FragmentFullyCoveredEXT),
            ),
            System::StencilRef => (
                built_in::FragStencilRefEXT,
                Ints(1),
                Some(capability::StencilExportEXT),
            ),
            System::IsFrontFace => (built_in::FrontFacing, Bool, None),
            System::SampleIndex => (
                built_in::SampleId,
                Ints(1),
                Some(capability::SampleRateShading),
            ),
            System::VertexId | System::VulkanVertexId => (built_in::VertexIndex, Ints(1), None),
            System::InstanceId | System::VulkanInstanceId => {
                (built_in::InstanceIndex, Ints(1), None)
            }
            System::StartVertex => (
                built_in::BaseVertex,
                Ints(1),
                Some(capability::DrawParameters),
            ),
            System::StartInstance => (
                built_in::BaseInstance,
                Ints(1),
                Some(capability::DrawParameters),
            ),
            System::DrawIndex => (
                built_in::DrawIndex,
                Ints(1),
                Some(capability::DrawParameters),
            ),
            System::PrimitiveId => (
                built_in::PrimitiveId,
                Ints(1),
                fragment.then_some(capability::Geometry),
            ),
            System::Barycentrics => (
                if interp.no_perspective {
                    built_in::BaryCoordNoPerspKHR
                } else {
                    built_in::BaryCoordKHR
                },
                Floats(3),
                Some(capability::FragmentBarycentricKHR),
            ),
            System::ViewId => (built_in::ViewIndex, Ints(1), Some(capability::MultiView)),
            System::ViewportArrayIndex => {
                if fragment || geometry {
                    self.capability(capability::MultiViewport);
                }
                let c = routing(self, capability::ShaderViewportIndex);
                (built_in::ViewportIndex, Ints(1), c)
            }
            System::RenderTargetArrayIndex => {
                if fragment {
                    self.capability(capability::Geometry);
                }
                let c = routing(self, capability::ShaderLayer);
                (built_in::Layer, Ints(1), c)
            }
            System::ClipDistance => (
                built_in::ClipDistance,
                Distances,
                Some(capability::ClipDistance),
            ),
            System::CullDistance => (
                built_in::CullDistance,
                Distances,
                Some(capability::CullDistance),
            ),
            System::PointSize => {
                let c = match (patches, geometry) {
                    (true, _) => Some(capability::TessellationPointSize),
                    (_, true) => Some(capability::GeometryPointSize),
                    _ => None,
                };
                (built_in::PointSize, Floats(1), c)
            }
            System::PointCoord => (built_in::PointCoord, Floats(2), None),
            System::ShadingRate => (
                if output {
                    built_in::PrimitiveShadingRateKHR
                } else {
                    built_in::ShadingRateKHR
                },
                Ints(1),
                Some(capability::FragmentShadingRateKHR),
            ),
            System::DispatchThreadId => (built_in::GlobalInvocationId, Ints(3), None),
            System::GroupId => (built_in::WorkgroupId, Ints(3), None),
            System::GroupThreadId => (built_in::LocalInvocationId, Ints(3), None),
            System::GroupCount => (built_in::NumWorkgroups, Ints(3), None),
            // Passes make it a constant.
            System::GroupSize => (built_in::WorkgroupSize, Ints(3), None),
            System::GroupIndex => (built_in::LocalInvocationIndex, Ints(1), None),
            System::GsInstanceId | System::OutputControlPointId => {
                (built_in::InvocationId, Ints(1), None)
            }
            System::TessFactor => (built_in::TessLevelOuter, Array(Scalar::F32, 4), None),
            System::InsideTessFactor => (built_in::TessLevelInner, Array(Scalar::F32, 2), None),
            System::DomainLocation => (built_in::TessCoord, Floats(3), None),
            // How many there are depends on the type.
            System::PrimitiveIndices => (
                built_in::PrimitivePointIndicesEXT,
                Ints(1),
                Some(capability::MeshShadingEXT),
            ),
            System::MeshPayload => {
                self.internal(text!("the payload of a mesh is not a built-in variable"));
                (0, Ints(1), None)
            }
            System::CullPrimitive => (
                built_in::CullPrimitiveEXT,
                Bool,
                Some(capability::MeshShadingEXT),
            ),
            System::WaveIndex => (
                built_in::SubgroupId,
                Ints(1),
                Some(capability::GroupNonUniform),
            ),
            System::WaveCount => (
                built_in::NumSubgroups,
                Ints(1),
                Some(capability::GroupNonUniform),
            ),
            System::DeviceIndex => (
                built_in::DeviceIndex,
                Ints(1),
                Some(capability::DeviceGroup),
            ),
            System::FragSize => (
                built_in::FragSizeEXT,
                Ints(2),
                Some(capability::FragmentDensityEXT),
            ),
            System::FragInvocationCount => (
                built_in::FragInvocationCountEXT,
                Ints(1),
                Some(capability::FragmentDensityEXT),
            ),
            System::SamplePosition => (
                built_in::SamplePosition,
                Floats(2),
                Some(capability::SampleRateShading),
            ),
            System::WaveLaneCount => (
                built_in::SubgroupSize,
                Ints(1),
                Some(capability::GroupNonUniform),
            ),
            System::WaveLaneIndex | System::QuadLaneIndex => (
                built_in::SubgroupLocalInvocationId,
                Ints(1),
                Some(capability::GroupNonUniform),
            ),
        };
        BuiltIn {
            number,
            form,
            needs,
        }
    }
}
