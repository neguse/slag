//! Rays that a shader follows by itself.

use super::func::Body;
use super::names::{capability, op};
use slag_base::List;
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
    }
}

/// What a device needs besides queries to answer a question.
fn capability_of(v: RayValue) -> Option<u32> {
    use RayValue::*;
    match v {
        TrianglePositions => Some(capability::RayQueryPositionFetchKHR),
        ClusterId => Some(capability::RayTracingClusterAccelerationStructureNV),
        SpherePosition | SphereRadius | IsSphere => Some(capability::RayTracingSpheresGeometryNV),
        SweptPositions | SweptRadii | SweptParameter | IsSwept => {
            Some(capability::RayTracingLinearSweptSpheresGeometryNV)
        }
        _ => None,
    }
}

impl Body<'_, '_> {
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
        if let Some(c) = capability_of(value) {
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
}
