//! Rays: those that a shader follows by itself, and the shaders that a ray runs.

use super::emit::Emitter;
use super::func::Body;
use super::names::{built_in, capability, decoration, memory_access, op, storage_class};
use super::system::Words;
use crate::flags;
use slag_base::{List, text};
use slag_ir::rays::COMMITTED;
use slag_ir::*;

/// The instruction for a question to a query, and whether it has an operand for the hit that is meant.
fn question(v: RayValue) -> (u16, bool) {
    use RayValue::*;
    match v {
        MinDistance => (op::RayQueryGetRayTMinKHR, false),
        Flags => (op::RayQueryGetRayFlagsKHR, false),
        WorldOrigin => (op::RayQueryGetWorldRayOriginKHR, false),
        WorldDirection => (op::RayQueryGetWorldRayDirectionKHR, false),
        NonOpaqueBox => (op::RayQueryGetIntersectionCandidateAABBOpaqueKHR, false),
        HitType => (op::RayQueryGetIntersectionTypeKHR, true),
        Distance => (op::RayQueryGetIntersectionTKHR, true),
        ObjectOrigin => (op::RayQueryGetIntersectionObjectRayOriginKHR, true),
        ObjectDirection => (op::RayQueryGetIntersectionObjectRayDirectionKHR, true),
        ObjectToWorld => (op::RayQueryGetIntersectionObjectToWorldKHR, true),
        WorldToObject => (op::RayQueryGetIntersectionWorldToObjectKHR, true),
        InstanceIndex => (op::RayQueryGetIntersectionInstanceIdKHR, true),
        InstanceId => (op::RayQueryGetIntersectionInstanceCustomIndexKHR, true),
        PrimitiveIndex => (op::RayQueryGetIntersectionPrimitiveIndexKHR, true),
        GeometryIndex => (op::RayQueryGetIntersectionGeometryIndexKHR, true),
        RecordOffset => (
            op::RayQueryGetIntersectionInstanceShaderBindingTableRecordOffsetKHR,
            true,
        ),
        Barycentrics => (op::RayQueryGetIntersectionBarycentricsKHR, true),
        FrontFace => (op::RayQueryGetIntersectionFrontFaceKHR, true),
        TrianglePositions => (op::RayQueryGetIntersectionTriangleVertexPositionsKHR, true),
        ClusterId => (op::RayQueryGetIntersectionClusterIdNV, true),
        SpherePosition => (op::RayQueryGetIntersectionSpherePositionNV, true),
        SphereRadius => (op::RayQueryGetIntersectionSphereRadiusNV, true),
        SweptPositions => (op::RayQueryGetIntersectionLSSPositionsNV, true),
        SweptRadii => (op::RayQueryGetIntersectionLSSRadiiNV, true),
        SweptParameter => (op::RayQueryGetIntersectionLSSHitValueNV, true),
        IsSphere => (op::RayQueryIsSphereHitNV, true),
        IsSwept => (op::RayQueryIsLSSHitNV, true),
        // Only a shader that a ray runs has them.
        LaunchIndex | LaunchSize | HitKind | Time => (op::Nop, false),
        // Only a hit object has them.
        IsMiss | IsHit | IsEmpty | Record | RecordAddress | RootConstant => (op::Nop, false),
    }
}

/// The input variable with a value of the ray or the hit for which a shader runs.
fn variable_of(v: RayValue) -> Option<u32> {
    use RayValue::*;
    Some(match v {
        LaunchIndex => built_in::LaunchIdKHR,
        LaunchSize => built_in::LaunchSizeKHR,
        HitKind => built_in::HitKindKHR,
        Time => built_in::CurrentRayTimeNV,
        MinDistance => built_in::RayTminKHR,
        Distance => built_in::RayTmaxKHR,
        Flags => built_in::IncomingRayFlagsKHR,
        WorldOrigin => built_in::WorldRayOriginKHR,
        WorldDirection => built_in::WorldRayDirectionKHR,
        ObjectOrigin => built_in::ObjectRayOriginKHR,
        ObjectDirection => built_in::ObjectRayDirectionKHR,
        ObjectToWorld => built_in::ObjectToWorldKHR,
        WorldToObject => built_in::WorldToObjectKHR,
        InstanceIndex => built_in::InstanceId,
        InstanceId => built_in::InstanceCustomIndexKHR,
        PrimitiveIndex => built_in::PrimitiveId,
        GeometryIndex => built_in::RayGeometryIndexKHR,
        TrianglePositions => built_in::HitTriangleVertexPositionsKHR,
        ClusterId => built_in::ClusterIDNV,
        SpherePosition => built_in::HitSpherePositionNV,
        SphereRadius => built_in::HitSphereRadiusNV,
        SweptPositions => built_in::HitLSSPositionsNV,
        SweptRadii => built_in::HitLSSRadiiNV,
        IsSphere => built_in::HitIsSphereNV,
        IsSwept => built_in::HitIsLSSNV,
        HitType | RecordOffset | Barycentrics | FrontFace | NonOpaqueBox | SweptParameter
        | IsMiss | IsHit | IsEmpty | Record | RecordAddress | RootConstant => {
            return None;
        }
    })
}

/// The storage class for what the stages exchange.
pub fn class_of(space: Space) -> Option<u32> {
    Some(match space {
        Space::Payload => storage_class::TaskPayloadWorkgroupEXT,
        Space::RayPayload => storage_class::RayPayloadKHR,
        Space::RayPayloadIn => storage_class::IncomingRayPayloadKHR,
        Space::CallableData => storage_class::CallableDataKHR,
        Space::CallableDataIn => storage_class::IncomingCallableDataKHR,
        Space::HitAttribute => storage_class::HitAttributeKHR,
        _ => return None,
    })
}

/// What a device needs besides queries or the stages to answer a question.
pub fn capability_of(v: RayValue, in_query: bool) -> Option<u32> {
    use RayValue::*;
    match v {
        TrianglePositions if in_query => Some(capability::RayQueryPositionFetchKHR),
        TrianglePositions => Some(capability::RayTracingPositionFetchKHR),
        Time => Some(capability::RayTracingMotionBlurNV),
        ClusterId => Some(capability::RayTracingClusterAccelerationStructureNV),
        SpherePosition | SphereRadius | IsSphere => Some(capability::RayTracingSpheresGeometryNV),
        SweptPositions | SweptRadii | SweptParameter | IsSwept => {
            Some(capability::RayTracingLinearSweptSpheresGeometryNV)
        }
        _ => None,
    }
}

impl Body<'_, '_> {
    /// Names the features that the flags of a new ray belong to.
    pub fn ray_flags(&mut self, id: InstId) {
        let flags = flags::of(self.e.m, self.b, id);
        if flags & flags::SKIPS != 0 {
            // Queries and stages can both do it, and a module may have only one of them.
            let extension = match self.b.insts[id].op {
                Op::RayQuery => "SPV_KHR_ray_query",
                _ => "SPV_KHR_ray_tracing",
            };
            let c = capability::RayTraversalPrimitiveCullingKHR;
            self.e.w.capability_by(c, extension);
        }
        if flags & flags::MICROMAPS != 0 {
            let c = capability::RayTracingOpacityMicromapKHR;
            self.e.w.capability_by(c, "SPV_EXT_opacity_micromap");
        }
    }
    /// One step of a search.
    pub fn ray_query(&mut self, i: &Inst, args: &[Val]) {
        let step = RayStep::from_bits(i.data);
        let query = self.place(args[0]);
        let mut words = List::from([self.pointer(&query)]);
        for &a in &args[1..] {
            words.push(match self.type_of(a) {
                Type::AccelerationStructure => self.bound(a),
                _ => self.id(a),
            });
        }
        let instruction = match step {
            RayStep::Trace => op::RayQueryInitializeKHR,
            RayStep::Proceed => {
                let bool_ = Type::Scalar(Scalar::Bool);
                let id = self.op(op::RayQueryProceedKHR, bool_, &words);
                return self.set(i, 0, id);
            }
            RayStep::Abort => op::RayQueryTerminateKHR,
            RayStep::CommitTriangle => op::RayQueryConfirmIntersectionKHR,
            RayStep::CommitBox => op::RayQueryGenerateIntersectionKHR,
        };
        self.stmt(instruction, &words);
    }
    pub fn ray_query_get(&mut self, i: &Inst, args: &[Val]) {
        let Some(result) = i.results.first() else {
            return;
        };
        let value = RayValue::from_bits(i.data);
        if let Some(c) = capability_of(value, true) {
            self.e.capability(c);
            // The extensions of vendors build on this version. The one for positions does not.
            if value != RayValue::TrianglePositions {
                self.e.need((1, 4), "clusters, spheres and swept spheres");
            }
        }
        let query = self.place(args[0]);
        let mut words = List::from([self.pointer(&query)]);
        let (instruction, has_hit) = question(value);
        if has_hit {
            words.push(self.e.uint((i.data & COMMITTED != 0) as u32));
        }
        let ty = self.e.type_id(self.b.values[result]);
        let mut id = self.op_as(instruction, ty, &words);
        if value == RayValue::NonOpaqueBox {
            let bool_ = Type::Scalar(Scalar::Bool);
            id = self.op(op::LogicalNot, bool_, &[id]);
        }
        self.set(i, 0, id);
    }
    /// Runs the shaders of what a ray hits.
    pub fn trace_ray(&mut self, args: &[Val]) {
        self.e.need_rays();
        let mut words = List::from([self.bound(args[0])]);
        words.extend(args[1..10].iter().map(|&a| self.id(a)));
        let instruction = match args.get(11) {
            Some(&time) => {
                self.e.capability(capability::RayTracingMotionBlurNV);
                words.push(self.id(time));
                op::TraceRayMotionNV
            }
            None => op::TraceRayKHR,
        };
        let payload = self.place(args[10]);
        words.push(self.pointer(&payload));
        self.stmt(instruction, &words);
    }
    pub fn call_shader(&mut self, args: &[Val]) {
        self.e.need_rays();
        let index = self.id(args[0]);
        let data = self.place(args[1]);
        let words = [index, self.pointer(&data)];
        self.stmt(op::ExecuteCallableKHR, &words);
    }
    pub fn report_hit(&mut self, i: &Inst, args: &[Val]) {
        self.e.need_rays();
        let words = [self.id(args[0]), self.id(args[1])];
        let bool_ = Type::Scalar(Scalar::Bool);
        let id = self.op(op::ReportIntersectionKHR, bool_, &words);
        self.set(i, 0, id);
    }
    pub fn end_hit(&mut self, i: &Inst) {
        self.e.need_rays();
        let instruction = match HitEnd::from_bits(i.data) {
            HitEnd::Ignore => op::IgnoreIntersectionKHR,
            HitEnd::Accept => op::TerminateRayKHR,
        };
        self.stmt(instruction, &[]);
        // It ends the block like a jump.
        self.block = 0;
    }
    pub fn ray_get(&mut self, i: &Inst) {
        let Some(result) = i.results.first() else {
            return;
        };
        self.e.need_rays();
        let value = RayValue::from_bits(i.data);
        let Some(number) = variable_of(value) else {
            let what = text!("the value {} outside of a query", value.name());
            self.e.unsupported(&what);
            return;
        };
        if let Some(c) = capability_of(value, false) {
            self.e.capability(c);
        }
        let ty = self.e.type_id(self.b.values[result]);
        let class = storage_class::Input;
        let id = self
            .e
            .built_in_variable(number, class, ty, Words::default());
        self.touch(id, class);
        let words = self.e.volatile_load(id);
        let v = self.op_as(op::Load, ty, &words);
        self.set(i, 0, v);
    }
}

impl Emitter<'_> {
    /// Says that the module uses the stages of ray tracing or what belongs to them.
    pub fn need_rays(&mut self) {
        // The extension needs this version.
        self.need((1, 4), "a ray tracing shader");
        self.capability(capability::RayTracingKHR);
    }
    /// Whether an input variable can change while a shader of the module runs.
    ///
    /// A thread can go on in another subgroup after it has started a ray, and an intersection shader changes the length of the ray.
    fn is_volatile(&self, number: u32) -> bool {
        let mut stages = self.m.entries.iter().map(|(_, e)| e.stage);
        match number {
            built_in::RayTmaxKHR => stages.any(|s| s == Stage::Intersection),
            built_in::SubgroupSize
            | built_in::SubgroupLocalInvocationId
            | built_in::SubgroupEqMask
            | built_in::SubgroupGeMask
            | built_in::SubgroupGtMask
            | built_in::SubgroupLeMask
            | built_in::SubgroupLtMask
            | built_in::SMIDNV
            | built_in::WarpIDNV => stages.any(|s| s.is_of_rays() && s != Stage::AnyHit),
            _ => false,
        }
    }
    /// Remembers that every load of a built-in variable has to look again.
    pub fn mark_volatile(&mut self, id: u32, number: u32) {
        if !self.is_volatile(number) {
            return;
        }
        // In the model of Vulkan every access says this by itself.
        if self.has_vulkan_memory {
            self.volatile.insert(id);
        } else {
            self.w.decorate(id, decoration::Volatile, &[]);
        }
    }
    /// The operands for a load of a whole input variable.
    pub fn volatile_load(&self, id: u32) -> List<u32> {
        let mut words = List::from([id]);
        if self.volatile.contains(&id) {
            words.push(memory_access::Volatile);
        }
        words
    }
}
