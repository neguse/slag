//! Hit objects: what a ray has found, before its shaders run.

use super::emit::Emitter;
use super::func::Body;
use super::names::{capability, op};
use super::rays::capability_of;
use crate::hits::{Vendor, is_zero};
use slag_base::{List, text};
use slag_ir::*;

/// The instruction of the extension of the vendor and the one of the extension for all. 0 stands for none.
fn question(v: RayValue) -> [u16; 2] {
    use RayValue::*;
    match v {
        IsMiss => [op::HitObjectIsMissNV, op::HitObjectIsMissEXT],
        IsHit => [op::HitObjectIsHitNV, op::HitObjectIsHitEXT],
        IsEmpty => [op::HitObjectIsEmptyNV, op::HitObjectIsEmptyEXT],
        Record => [
            op::HitObjectGetShaderBindingTableRecordIndexNV,
            op::HitObjectGetShaderBindingTableRecordIndexEXT,
        ],
        RecordAddress => [
            op::HitObjectGetShaderRecordBufferHandleNV,
            op::HitObjectGetShaderRecordBufferHandleEXT,
        ],
        InstanceIndex => [op::HitObjectGetInstanceIdNV, op::HitObjectGetInstanceIdEXT],
        InstanceId => [
            op::HitObjectGetInstanceCustomIndexNV,
            op::HitObjectGetInstanceCustomIndexEXT,
        ],
        GeometryIndex => [
            op::HitObjectGetGeometryIndexNV,
            op::HitObjectGetGeometryIndexEXT,
        ],
        PrimitiveIndex => [
            op::HitObjectGetPrimitiveIndexNV,
            op::HitObjectGetPrimitiveIndexEXT,
        ],
        HitKind => [op::HitObjectGetHitKindNV, op::HitObjectGetHitKindEXT],
        ObjectOrigin => [
            op::HitObjectGetObjectRayOriginNV,
            op::HitObjectGetObjectRayOriginEXT,
        ],
        ObjectDirection => [
            op::HitObjectGetObjectRayDirectionNV,
            op::HitObjectGetObjectRayDirectionEXT,
        ],
        WorldOrigin => [
            op::HitObjectGetWorldRayOriginNV,
            op::HitObjectGetWorldRayOriginEXT,
        ],
        WorldDirection => [
            op::HitObjectGetWorldRayDirectionNV,
            op::HitObjectGetWorldRayDirectionEXT,
        ],
        MinDistance => [op::HitObjectGetRayTMinNV, op::HitObjectGetRayTMinEXT],
        Distance => [op::HitObjectGetRayTMaxNV, op::HitObjectGetRayTMaxEXT],
        Time => [
            op::HitObjectGetCurrentTimeNV,
            op::HitObjectGetCurrentTimeEXT,
        ],
        ObjectToWorld => [
            op::HitObjectGetObjectToWorldNV,
            op::HitObjectGetObjectToWorldEXT,
        ],
        WorldToObject => [
            op::HitObjectGetWorldToObjectNV,
            op::HitObjectGetWorldToObjectEXT,
        ],
        Flags => [0, op::HitObjectGetRayFlagsEXT],
        TrianglePositions => [0, op::HitObjectGetIntersectionTriangleVertexPositionsEXT],
        ClusterId => [op::HitObjectGetClusterIdNV, 0],
        SpherePosition => [op::HitObjectGetSpherePositionNV, 0],
        SphereRadius => [op::HitObjectGetSphereRadiusNV, 0],
        SweptPositions => [op::HitObjectGetLSSPositionsNV, 0],
        SweptRadii => [op::HitObjectGetLSSRadiiNV, 0],
        IsSphere => [op::HitObjectIsSphereHitNV, 0],
        IsSwept => [op::HitObjectIsLSSHitNV, 0],
        LaunchIndex | LaunchSize | HitType | RecordOffset | Barycentrics | FrontFace
        | NonOpaqueBox | SweptParameter | RootConstant => [0, 0],
    }
}

impl Emitter<'_> {
    /// Says that the module uses hit objects, and tells from whom it has them.
    pub fn need_hits(&mut self) -> Vendor {
        self.need_rays();
        let vendor = match self.hits_of {
            Some(v) => v,
            None => Vendor::of(self.m, self.options.has_nv_hits),
        };
        self.hits_of = Some(vendor);
        self.capability(match vendor {
            Vendor::Nv => capability::ShaderInvocationReorderNV,
            Vendor::Ext => capability::ShaderInvocationReorderEXT,
        });
        // Both extensions build on addresses in the memory of the device, which this version has by itself.
        _ = self
            .w
            .need_either((1, 5), "SPV_KHR_physical_storage_buffer");
        vendor
    }
    pub fn hit_type(&mut self) -> u32 {
        let instruction = match self.need_hits() {
            Vendor::Nv => op::TypeHitObjectNV,
            Vendor::Ext => op::TypeHitObjectEXT,
        };
        self.w.declare(instruction, None, &[])
    }
}

impl Body<'_, '_> {
    /// Says that only the extension of the other one can do it.
    fn lacks_hit(&mut self, what: &str, vendor: Vendor) {
        let (extension, other) = match vendor {
            Vendor::Nv => ("SPV_NV_shader_invocation_reorder", "EXT"),
            Vendor::Ext => ("SPV_EXT_shader_invocation_reorder", "NV"),
        };
        let what = text!("{what} together with {extension}");
        let help = text!("ask for the capability 'spvShaderInvocationReorder{other}' instead");
        self.e.refuse(&what, &help);
    }
    /// Fills a hit object or uses one.
    pub fn hit_object(&mut self, i: &Inst, args: &[Val]) {
        let vendor = self.e.need_hits();
        let hit = self.place(args[0]);
        let mut words = List::from([self.pointer(&hit)]);
        for &a in &args[1..] {
            words.push(match self.type_of(a) {
                Type::AccelerationStructure => self.bound(a),
                Type::Ptr { .. } => {
                    let place = self.place(a);
                    self.pointer(&place)
                }
                _ => self.id(a),
            });
        }
        let is_nv = vendor == Vendor::Nv;
        let step = HitStep::from_bits(i.data);
        // The time comes before what the shader exchanges with others.
        let has_time = match step {
            HitStep::Trace => words.len() > 12,
            HitStep::Make => words.len() > 13,
            HitStep::MakeAt => words.len() > 12,
            HitStep::Miss => words.len() > 7,
            _ => false,
        };
        if has_time {
            self.e.capability(capability::RayTracingMotionBlurNV);
            if step != HitStep::Miss {
                let n = words.len();
                words.swap(n - 2, n - 1);
            }
        }
        let instruction = match (step, has_time) {
            (HitStep::Trace, false) if is_nv => op::HitObjectTraceRayNV,
            (HitStep::Trace, false) => op::HitObjectTraceRayEXT,
            (HitStep::Trace, true) if is_nv => op::HitObjectTraceRayMotionNV,
            (HitStep::Trace, true) => op::HitObjectTraceRayMotionEXT,
            (HitStep::Make | HitStep::MakeAt, _) => {
                // The primitive comes before the geometry here.
                words.swap(3, 4);
                match (step, has_time) {
                    (HitStep::Make, false) => op::HitObjectRecordHitNV,
                    (HitStep::Make, true) => op::HitObjectRecordHitMotionNV,
                    (_, false) => op::HitObjectRecordHitWithIndexNV,
                    (_, true) => op::HitObjectRecordHitWithIndexMotionNV,
                }
            }
            (HitStep::Miss, _) if is_nv => {
                if !is_zero(self.e.m, args[1]) {
                    self.lacks_hit("a miss with ray flags", vendor);
                }
                words.remove(1);
                match has_time {
                    true => op::HitObjectRecordMissMotionNV,
                    false => op::HitObjectRecordMissNV,
                }
            }
            (HitStep::Miss, false) => op::HitObjectRecordMissEXT,
            (HitStep::Miss, true) => op::HitObjectRecordMissMotionEXT,
            (HitStep::Empty, _) if is_nv => op::HitObjectRecordEmptyNV,
            (HitStep::Empty, _) => op::HitObjectRecordEmptyEXT,
            (HitStep::Invoke, _) if is_nv => op::HitObjectExecuteShaderNV,
            (HitStep::Invoke, _) => op::HitObjectExecuteShaderEXT,
            (HitStep::Attributes, _) if is_nv => op::HitObjectGetAttributesNV,
            (HitStep::Attributes, _) => op::HitObjectGetAttributesEXT,
            (HitStep::SetRecord, _) if !is_nv => op::HitObjectSetShaderBindingTableRecordIndexEXT,
            (HitStep::SetRecord, _) => {
                return self.lacks_hit("another record for a hit object", vendor);
            }
            (HitStep::FromQuery, _) => {
                let what = text!("a hit object from a ray query in SPIR-V");
                return self.e.unsupported(&what);
            }
        };
        self.stmt(instruction, &words);
    }
    pub fn hit_object_get(&mut self, i: &Inst, args: &[Val]) {
        let Some(result) = i.results.first() else {
            return;
        };
        let vendor = self.e.need_hits();
        let value = RayValue::from_bits(i.data);
        let instruction = question(value)[(vendor == Vendor::Ext) as usize];
        if instruction == 0 {
            return self.lacks_hit(&text!("the value {} of a hit object", value.name()), vendor);
        }
        if let Some(c) = capability_of(value, false) {
            self.e.capability(c);
        }
        let hit = self.place(args[0]);
        let words = [self.pointer(&hit)];
        let ty = self.e.type_id(self.b.values[result]);
        let id = self.op_as(instruction, ty, &words);
        self.set(i, 0, id);
    }
    /// Lets threads with similar work go on together.
    pub fn reorder_thread(&mut self, args: &[Val]) {
        let is_nv = self.e.need_hits() == Vendor::Nv;
        let has_hit = args.len() != 2;
        let mut words = List::new();
        for (k, &a) in args.iter().enumerate() {
            words.push(if has_hit && k == 0 {
                let hit = self.place(a);
                self.pointer(&hit)
            } else {
                self.id(a)
            });
        }
        self.stmt(
            match (has_hit, is_nv) {
                (true, true) => op::ReorderThreadWithHitObjectNV,
                (true, false) => op::ReorderThreadWithHitObjectEXT,
                (false, true) => op::ReorderThreadWithHintNV,
                (false, false) => op::ReorderThreadWithHintEXT,
            },
            &words,
        );
    }
}
