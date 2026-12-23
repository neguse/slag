// Hits as values, which a program can keep, sort the threads by, and hand to the shaders of the hit later.

#define MOST cuda_glsl_hlsl_spirv
#define THREE cuda_glsl_spirv
#define PLAIN ser_raygen_closesthit_miss
#define MOTION ser_motion_raygen_closesthit_miss
#define ALL_NEED [require(MOST, PLAIN)]
#define D3D_NEEDS [require(hlsl, ser_dxr_raygen_closesthit_miss)]
#define VULKAN_NEEDS [require(glsl_spirv, PLAIN)]
#define NVAPI_NEEDS [require(nvapi, PLAIN)]

#define RECORDS uint RayContributionToHitGroupIndex, uint MultiplierForGeometryContributionToHitGroupIndex
#define HIT uint InstanceIndex, uint GeometryIndex, uint PrimitiveIndex, uint HitKind
#define RAY Ray.Origin, Ray.TMin, Ray.Direction, Ray.TMax
#define TRACE AccelerationStructure, RayFlags, InstanceInclusionMask, RayContributionToHitGroupIndex, MultiplierForGeometryContributionToHitGroupIndex, MissShaderIndex, RAY
#define MAKE AccelerationStructure, InstanceIndex, GeometryIndex, PrimitiveIndex, HitKind
#define GET(TYPE, NAME, WHAT, NEEDED) [__op("hit_object_get." WHAT)] [NonUniformReturn] NEEDED TYPE NAME();
#define SAME(TYPE, NAME, FORM, NEEDED) [ForceInline] [NonUniformReturn] NEEDED TYPE NAME() { return FORM; }
#define NEW(STEP) { HitObject hit; hit.STEP; return hit; }
// The cases of a switch say where a function runs, and 'default' would say nothing.
#define ANY case cuda: case glsl: case hlsl: case spirv:
#define ONLY_EXT(WHAT, FORM) \
    __target_switch \
    { \
    case spvShaderInvocationReorderNV: \
    case _GL_NV_shader_invocation_reorder: static_assert(false, "SPV_NV_shader_invocation_reorder has no instruction for " WHAT "; use SPV_EXT_shader_invocation_reorder"); FORM; \
    ANY FORM; \
    }

[__magic("hit_object")] [__NonCopyableType]
struct HitObject
{
    __init() {}

    [__op("hit_object.trace")] [mutating] internal void __trace<T>(RaytracingAccelerationStructure scene, uint flags, uint mask, uint offset, uint stride, uint miss, float3 origin, float tMin, float3 direction, float tMax, __ref T payload);
    [__op("hit_object.trace")] [mutating] internal void __traceMoving<T>(RaytracingAccelerationStructure scene, uint flags, uint mask, uint offset, uint stride, uint miss, float3 origin, float tMin, float3 direction, float tMax, __ref T payload, float time);
    ALL_NEED [ForceInline]
    static HitObject TraceRay<T>(RaytracingAccelerationStructure AccelerationStructure, uint RayFlags, uint InstanceInclusionMask, RECORDS, uint MissShaderIndex, RayDesc Ray, inout T Payload) NEW(__trace(TRACE, Payload))
    [require(THREE, MOTION)] [ForceInline]
    static HitObject TraceMotionRay<T>(RaytracingAccelerationStructure AccelerationStructure, uint RayFlags, uint InstanceInclusionMask, RECORDS, uint MissShaderIndex, RayDesc Ray, float CurrentTime, inout T Payload) NEW(__traceMoving(TRACE, Payload, CurrentTime))

    [__op("hit_object.make")] [mutating] internal void __make<T>(RaytracingAccelerationStructure scene, uint instance, uint geometry, uint primitive, uint kind, uint offset, uint stride, float3 origin, float tMin, float3 direction, float tMax, T attributes);
    [__op("hit_object.make")] [mutating] internal void __makeMoving<T>(RaytracingAccelerationStructure scene, uint instance, uint geometry, uint primitive, uint kind, uint offset, uint stride, float3 origin, float tMin, float3 direction, float tMax, T attributes, float time);
    [__op("hit_object.make_at")] [mutating] internal void __makeAt<T>(RaytracingAccelerationStructure scene, uint instance, uint geometry, uint primitive, uint kind, uint record, float3 origin, float tMin, float3 direction, float tMax, T attributes);
    [__op("hit_object.make_at")] [mutating] internal void __makeMovingAt<T>(RaytracingAccelerationStructure scene, uint instance, uint geometry, uint primitive, uint kind, uint record, float3 origin, float tMin, float3 direction, float tMax, T attributes, float time);
    [require(cuda, PLAIN)] [require(glsl_spirv, ser_nv_raygen_closesthit_miss)] NVAPI_NEEDS D3D_NEEDS [ForceInline]
    static HitObject MakeHit<attr_t>(RaytracingAccelerationStructure AccelerationStructure, HIT, RECORDS, RayDesc Ray, attr_t attributes) NEW(__make(MAKE, RayContributionToHitGroupIndex, MultiplierForGeometryContributionToHitGroupIndex, RAY, attributes))
    [require(cuda, MOTION)] [require(glsl_spirv, ser_nv_motion_raygen_closesthit_miss)] [ForceInline]
    static HitObject MakeMotionHit<attr_t>(RaytracingAccelerationStructure AccelerationStructure, HIT, RECORDS, RayDesc Ray, float CurrentTime, attr_t attributes) NEW(__makeMoving(MAKE, RayContributionToHitGroupIndex, MultiplierForGeometryContributionToHitGroupIndex, RAY, attributes, CurrentTime))
    [require(cuda, PLAIN)] [require(glsl_spirv, ser_nv_raygen_closesthit_miss)] NVAPI_NEEDS D3D_NEEDS [ForceInline]
    static HitObject MakeHit<attr_t>(uint HitGroupRecordIndex, RaytracingAccelerationStructure AccelerationStructure, HIT, RayDesc Ray, attr_t attributes) NEW(__makeAt(MAKE, HitGroupRecordIndex, RAY, attributes))
    [require(cuda, MOTION)] [require(glsl_spirv, ser_nv_motion_raygen_closesthit_miss)] [ForceInline]
    static HitObject MakeMotionHit<attr_t>(uint HitGroupRecordIndex, RaytracingAccelerationStructure AccelerationStructure, HIT, RayDesc Ray, float CurrentTime, attr_t attributes) NEW(__makeMovingAt(MAKE, HitGroupRecordIndex, RAY, attributes, CurrentTime))

    [__op("hit_object.miss")] [mutating] internal void __miss(uint flags, uint miss, float3 origin, float tMin, float3 direction, float tMax);
    [__op("hit_object.miss")] [mutating] internal void __missMoving(uint flags, uint miss, float3 origin, float tMin, float3 direction, float tMax, float time);
    [__op("hit_object.empty")] [mutating] internal void __empty();
    [__op("hit_object.from_query")] [mutating] internal void __query<let flags : RAY_FLAG>(__constref RayQuery<flags> query);
    [__op("hit_object.from_query")] [mutating] internal void __queryBox<let flags : RAY_FLAG, T>(__constref RayQuery<flags> query, uint kind, T attributes);
    ALL_NEED [ForceInline] static HitObject MakeMiss(uint MissShaderIndex, RayDesc Ray) NEW(__miss(RAY_FLAG_NONE, MissShaderIndex, RAY))
    D3D_NEEDS VULKAN_NEEDS [ForceInline] static HitObject MakeMiss(uint RayFlags, uint MissShaderIndex, RayDesc Ray) NEW(__miss(RayFlags, MissShaderIndex, RAY))
    [require(THREE, MOTION)] [ForceInline] static HitObject MakeMotionMiss(uint MissShaderIndex, RayDesc Ray, float CurrentTime) NEW(__missMoving(RAY_FLAG_NONE, MissShaderIndex, RAY, CurrentTime))
    [require(THREE, PLAIN)] NVAPI_NEEDS D3D_NEEDS [ForceInline] static HitObject MakeNop() NEW(__empty())
    [require(hlsl, ser_dxr_raygen)] [ForceInline] static HitObject FromRayQuery<let rayFlagsGeneric : RAY_FLAG>(RayQuery<rayFlagsGeneric> Query) NEW(__query(Query))
    [require(hlsl, ser_dxr_raygen)] [ForceInline] static HitObject FromRayQuery<let rayFlagsGeneric : RAY_FLAG, attr_t>(RayQuery<rayFlagsGeneric> Query, uint CommittedCustomHitKind, attr_t CommittedCustomAttribs) NEW(__queryBox(Query, CommittedCustomHitKind, CommittedCustomAttribs))

    [__op("hit_object.invoke")] internal void __invoke<T>(__ref T payload);
    // The hit knows where it was found.
    [require(THREE, PLAIN)] NVAPI_NEEDS [ForceInline]
    static void Invoke<payload_t>(RaytracingAccelerationStructure AccelerationStructure, HitObject HitOrMiss, inout payload_t Payload) { HitOrMiss.__invoke(Payload); }
    D3D_NEEDS [require(THREE, PLAIN)] NVAPI_NEEDS [ForceInline]
    static void Invoke<payload_t>(HitObject HitOrMiss, inout payload_t Payload)
    {
        __target_switch
        {
        case hlsl_nvapi: static_assert(false, "NVAPI runs the shaders of a hit only with the acceleration structure as the first argument; compile without 'hlsl_nvapi', or give it");
        ANY HitOrMiss.__invoke(Payload);
        }
    }

    GET(bool, IsMiss, "is_miss", ALL_NEED)
    GET(bool, IsHit, "is_hit", ALL_NEED)
    GET(bool, IsNop, "is_empty", ALL_NEED)
    [__op("hit_object_get.world_origin")] internal float3 __origin();
    [__op("hit_object_get.min_distance")] internal float __nearest();
    [__op("hit_object_get.world_direction")] internal float3 __direction();
    [__op("hit_object_get.distance")] internal float __distance();
    SAME(RayDesc, GetRayDesc, RayDesc(__origin(), __nearest(), __direction(), __distance()), [require(THREE, PLAIN)] NVAPI_NEEDS)
    GET(uint, GetShaderTableIndex, "record", ALL_NEED)
    // Upstream lets a program change the record of a hit that it has only been given to look at.
    [__op("hit_object.set_record")] internal void __setRecord(uint index);
    [require(THREE, PLAIN)] D3D_NEEDS [ForceInline] void SetShaderTableIndex(uint RecordIndex) { ONLY_EXT("another record", __setRecord(RecordIndex)) }
    GET(uint, GetInstanceIndex, "instance_index", ALL_NEED)
    GET(uint, GetInstanceID, "instance_id", ALL_NEED)
    GET(uint, GetGeometryIndex, "geometry_index", ALL_NEED)
    GET(uint, GetPrimitiveIndex, "primitive_index", ALL_NEED)
    GET(uint, GetHitKind, "hit_kind", ALL_NEED)
    GET(float3, GetObjectRayOrigin, "object_origin", ALL_NEED)
    GET(float3, GetObjectRayDirection, "object_direction", ALL_NEED)
    GET(float4x3, GetWorldToObject, "world_to_object", [require(THREE, PLAIN)] NVAPI_NEEDS)
    GET(float4x3, GetObjectToWorld, "object_to_world", [require(THREE, PLAIN)] NVAPI_NEEDS)
    GET(float, GetCurrentTime, "time", [require(THREE, PLAIN)])
    GET(uint2, GetShaderRecordBufferHandle, "record_address", VULKAN_NEEDS)
    [__op("hit_object.attributes")] internal void __attributes<T>(__ref T attributes);
    ALL_NEED [ForceInline] attr_t GetAttributes<attr_t>() { attr_t attributes; __attributes(attributes); return attributes; }
    [__op("hit_object_get.triangle_positions")] internal float3[3] __corners();
    [ForceInline] [NonUniformReturn] [require(glsl_spirv, ser_position_raygen_closesthit_miss)] float3[3] GetTriangleVertexPositions() { ONLY_EXT("the positions of a triangle", return __corners()) }
    [__op("hit_object_get.root_constant")] [require(cuda_hlsl, PLAIN)] uint LoadLocalRootTableConstant(uint RootConstantOffsetInBytes);
    [__op("hit_object_get.flags")] internal uint __flags();
    [ForceInline] [NonUniformReturn] D3D_NEEDS VULKAN_NEEDS uint GetRayFlags() { ONLY_EXT("the flags of the ray", return __flags()) }
    GET(float, GetRayTMin, "min_distance", D3D_NEEDS VULKAN_NEEDS)
    GET(float, GetRayTCurrent, "distance", D3D_NEEDS [require(cuda, PLAIN)])
    GET(float3, GetWorldRayOrigin, "world_origin", D3D_NEEDS VULKAN_NEEDS)
    GET(float3, GetWorldRayDirection, "world_direction", D3D_NEEDS VULKAN_NEEDS)
    GET(float4x3, GetObjectToWorld4x3, "object_to_world", D3D_NEEDS)
    GET(float4x3, GetWorldToObject4x3, "world_to_object", D3D_NEEDS)
    SAME(float3x4, GetObjectToWorld3x4, transpose(GetObjectToWorld4x3()), D3D_NEEDS)
    SAME(float3x4, GetWorldToObject3x4, transpose(GetWorldToObject4x3()), D3D_NEEDS)

    [__op("hit_object_get.cluster_id")] internal uint __cluster();
    SAME(int, GetClusterID, __cluster(), [require(cuda_glsl_nvapi, PLAIN)] [require(spirv, spvShaderInvocationReorderNV)])
#define NEEDS [require(cuda_hlsl, raytracing_lss_ho)] [require(spirv, spvShaderInvocationReorderNV)]
    [__op("hit_object_get.sphere_position")] internal float3 __sphere();
    [__op("hit_object_get.sphere_radius")] internal float __radius();
    [__op("hit_object_get.swept_positions")] internal float3[2] __ends();
    [__op("hit_object_get.swept_radii")] internal float[2] __radii();
    SAME(float4, GetSpherePositionAndRadius, float4(__sphere(), __radius()), NEEDS)
    SAME(float2x4, GetLssPositionsAndRadii, __swept(__ends(), __radii()), NEEDS)
    GET(bool, IsSphereHit, "is_sphere", NEEDS)
    GET(bool, IsLssHit, "is_swept", NEEDS)
#undef NEEDS

    [__op("reorder_thread")] internal void __reorder();
    [__op("reorder_thread")] internal void __reorder(uint hint, uint bits);
}

[__op("reorder_thread")] internal void __reorder(uint hint, uint bits);
#define NEEDS [require(MOST, ser_raygen)] [ForceInline]
NEEDS void ReorderThread(uint CoherenceHint, uint NumCoherenceHintBitsFromLSB) { __reorder(CoherenceHint, NumCoherenceHintBitsFromLSB); }
NEEDS void ReorderThread(HitObject HitOrMiss, uint CoherenceHint, uint NumCoherenceHintBitsFromLSB) { HitOrMiss.__reorder(CoherenceHint, NumCoherenceHintBitsFromLSB); }
NEEDS void ReorderThread(HitObject HitOrMiss) { HitOrMiss.__reorder(); }
#undef NEEDS
#define NEEDS [require(hlsl, ser_dxr_raygen)] [ForceInline]
NEEDS void MaybeReorderThread(uint CoherenceHint, uint NumCoherenceHintBitsFromLSB) { __reorder(CoherenceHint, NumCoherenceHintBitsFromLSB); }
NEEDS void MaybeReorderThread(HitObject HitOrMiss, uint CoherenceHint, uint NumCoherenceHintBitsFromLSB) { HitOrMiss.__reorder(CoherenceHint, NumCoherenceHintBitsFromLSB); }
NEEDS void MaybeReorderThread(HitObject HitOrMiss) { HitOrMiss.__reorder(); }
#undef NEEDS
