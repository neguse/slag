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
#define GET(TYPE, NAME, WHAT, NEEDED) [ForceInline] NEEDED TYPE NAME();

[__magic("hit_object")] [__NonCopyableType]
struct HitObject
{
    __init();

    ALL_NEED [ForceInline]
    static HitObject TraceRay<T>(RaytracingAccelerationStructure AccelerationStructure, uint RayFlags, uint InstanceInclusionMask, RECORDS, uint MissShaderIndex, RayDesc Ray, inout T Payload);
    [require(THREE, MOTION)] [ForceInline]
    static HitObject TraceMotionRay<T>(RaytracingAccelerationStructure AccelerationStructure, uint RayFlags, uint InstanceInclusionMask, RECORDS, uint MissShaderIndex, RayDesc Ray, float CurrentTime, inout T Payload);

    [require(cuda, PLAIN)] [require(glsl_spirv, ser_nv_raygen_closesthit_miss)] NVAPI_NEEDS D3D_NEEDS [ForceInline]
    static HitObject MakeHit<attr_t>(RaytracingAccelerationStructure AccelerationStructure, HIT, RECORDS, RayDesc Ray, attr_t attributes);
    [require(cuda, MOTION)] [require(glsl_spirv, ser_nv_motion_raygen_closesthit_miss)] [ForceInline]
    static HitObject MakeMotionHit<attr_t>(RaytracingAccelerationStructure AccelerationStructure, HIT, RECORDS, RayDesc Ray, float CurrentTime, attr_t attributes);
    [require(cuda, PLAIN)] [require(glsl_spirv, ser_nv_raygen_closesthit_miss)] NVAPI_NEEDS D3D_NEEDS [ForceInline]
    static HitObject MakeHit<attr_t>(uint HitGroupRecordIndex, RaytracingAccelerationStructure AccelerationStructure, HIT, RayDesc Ray, attr_t attributes);
    [require(cuda, MOTION)] [require(glsl_spirv, ser_nv_motion_raygen_closesthit_miss)] [ForceInline]
    static HitObject MakeMotionHit<attr_t>(uint HitGroupRecordIndex, RaytracingAccelerationStructure AccelerationStructure, HIT, RayDesc Ray, float CurrentTime, attr_t attributes);

    ALL_NEED [ForceInline] static HitObject MakeMiss(uint MissShaderIndex, RayDesc Ray);
    D3D_NEEDS VULKAN_NEEDS [ForceInline] static HitObject MakeMiss(uint RayFlags, uint MissShaderIndex, RayDesc Ray);
    [require(THREE, MOTION)] [ForceInline] static HitObject MakeMotionMiss(uint MissShaderIndex, RayDesc Ray, float CurrentTime);
    [require(THREE, PLAIN)] NVAPI_NEEDS D3D_NEEDS [ForceInline] static HitObject MakeNop();
    [require(hlsl, ser_dxr_raygen)] [ForceInline] static HitObject FromRayQuery<let rayFlagsGeneric : RAY_FLAG>(RayQuery<rayFlagsGeneric> Query);
    [require(hlsl, ser_dxr_raygen)] [ForceInline] static HitObject FromRayQuery<let rayFlagsGeneric : RAY_FLAG, attr_t>(RayQuery<rayFlagsGeneric> Query, uint CommittedCustomHitKind, attr_t CommittedCustomAttribs);

    [require(THREE, PLAIN)] NVAPI_NEEDS [ForceInline]
    static void Invoke<payload_t>(RaytracingAccelerationStructure AccelerationStructure, HitObject HitOrMiss, inout payload_t Payload);
    D3D_NEEDS [require(THREE, PLAIN)] NVAPI_NEEDS [ForceInline]
    static void Invoke<payload_t>(HitObject HitOrMiss, inout payload_t Payload);

    GET(bool, IsMiss, "is_miss", ALL_NEED)
    GET(bool, IsHit, "is_hit", ALL_NEED)
    GET(bool, IsNop, "is_nop", ALL_NEED)
    GET(RayDesc, GetRayDesc, "", [require(THREE, PLAIN)] NVAPI_NEEDS)
    GET(uint, GetShaderTableIndex, "record_index", ALL_NEED)
    [require(THREE, PLAIN)] D3D_NEEDS [ForceInline] void SetShaderTableIndex(uint RecordIndex);
    GET(uint, GetInstanceIndex, "instance_index", ALL_NEED)
    GET(uint, GetInstanceID, "instance_custom_index", ALL_NEED)
    GET(uint, GetGeometryIndex, "geometry_index", ALL_NEED)
    GET(uint, GetPrimitiveIndex, "primitive_index", ALL_NEED)
    GET(uint, GetHitKind, "hit_kind", ALL_NEED)
    GET(float3, GetObjectRayOrigin, "object_ray_origin", ALL_NEED)
    GET(float3, GetObjectRayDirection, "object_ray_direction", ALL_NEED)
    GET(float4x3, GetWorldToObject, "world_to_object", [require(THREE, PLAIN)] NVAPI_NEEDS)
    GET(float4x3, GetObjectToWorld, "object_to_world", [require(THREE, PLAIN)] NVAPI_NEEDS)
    GET(float, GetCurrentTime, "ray_time", [require(THREE, PLAIN)])
    GET(uint2, GetShaderRecordBufferHandle, "record_handle", VULKAN_NEEDS)
    ALL_NEED [ForceInline] attr_t GetAttributes<attr_t>();
    GET(float3[3], GetTriangleVertexPositions, "triangle_positions", [require(glsl_spirv, ser_position_raygen_closesthit_miss)])
    [require(cuda_hlsl, PLAIN)] uint LoadLocalRootTableConstant(uint RootConstantOffsetInBytes);
    GET(uint, GetRayFlags, "ray_flags", D3D_NEEDS VULKAN_NEEDS)
    GET(float, GetRayTMin, "ray_t_min", D3D_NEEDS VULKAN_NEEDS)
    GET(float, GetRayTCurrent, "ray_t_current", D3D_NEEDS [require(cuda, PLAIN)])
    GET(float3, GetWorldRayOrigin, "world_ray_origin", D3D_NEEDS VULKAN_NEEDS)
    GET(float3, GetWorldRayDirection, "world_ray_direction", D3D_NEEDS VULKAN_NEEDS)
    GET(float3x4, GetObjectToWorld3x4, "", D3D_NEEDS)
    GET(float4x3, GetObjectToWorld4x3, "", D3D_NEEDS)
    GET(float3x4, GetWorldToObject3x4, "", D3D_NEEDS)
    GET(float4x3, GetWorldToObject4x3, "", D3D_NEEDS)

    GET(int, GetClusterID, "cluster_id", [require(cuda_glsl_nvapi, PLAIN)] [require(spirv, spvShaderInvocationReorderNV)])
#define NEEDS [require(cuda_hlsl, raytracing_lss_ho)] [require(spirv, spvShaderInvocationReorderNV)]
    [NonUniformReturn] NEEDS float4 GetSpherePositionAndRadius();
    [NonUniformReturn] NEEDS float2x4 GetLssPositionsAndRadii();
    [NonUniformReturn] NEEDS bool IsSphereHit();
    [NonUniformReturn] NEEDS bool IsLssHit();
#undef NEEDS
}

#define NEEDS [require(MOST, ser_raygen)] [ForceInline]
NEEDS void ReorderThread(uint CoherenceHint, uint NumCoherenceHintBitsFromLSB);
NEEDS void ReorderThread(HitObject HitOrMiss, uint CoherenceHint, uint NumCoherenceHintBitsFromLSB);
NEEDS void ReorderThread(HitObject HitOrMiss);
#undef NEEDS
#define NEEDS [require(hlsl, ser_dxr_raygen)] [ForceInline]
NEEDS void MaybeReorderThread(uint CoherenceHint, uint NumCoherenceHintBitsFromLSB);
NEEDS void MaybeReorderThread(HitObject HitOrMiss, uint CoherenceHint, uint NumCoherenceHintBitsFromLSB);
NEEDS void MaybeReorderThread(HitObject HitOrMiss);
#undef NEEDS
