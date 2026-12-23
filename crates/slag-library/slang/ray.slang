// Rays: where they come from, what they hit, and the stages that a hit starts.

#define THREE glsl_metal_spirv
#define FOUR glsl_hlsl_metal_spirv
#define MOST cuda_glsl_hlsl_spirv

typealias RAY_FLAG = uint;
static const RAY_FLAG RAY_FLAG_NONE = 0x00;
static const RAY_FLAG RAY_FLAG_FORCE_OPAQUE = 0x01;
static const RAY_FLAG RAY_FLAG_FORCE_NON_OPAQUE = 0x02;
static const RAY_FLAG RAY_FLAG_ACCEPT_FIRST_HIT_AND_END_SEARCH = 0x04;
static const RAY_FLAG RAY_FLAG_SKIP_CLOSEST_HIT_SHADER = 0x08;
static const RAY_FLAG RAY_FLAG_CULL_BACK_FACING_TRIANGLES = 0x10;
static const RAY_FLAG RAY_FLAG_CULL_FRONT_FACING_TRIANGLES = 0x20;
static const RAY_FLAG RAY_FLAG_CULL_OPAQUE = 0x40;
static const RAY_FLAG RAY_FLAG_CULL_NON_OPAQUE = 0x80;
static const RAY_FLAG RAY_FLAG_SKIP_TRIANGLES = 0x100;
static const RAY_FLAG RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES = 0x200;
static const RAY_FLAG RAY_FLAG_FORCE_OMM_2_STATE = 0x400;

struct RayDesc
{
    float3 Origin;
    float TMin;
    float3 Direction;
    float TMax;
}

[__magic("accel")]
struct RaytracingAccelerationStructure
{
    [require(glsl_spirv)] __init(uint64_t address);
}
extension RaytracingAccelerationStructure : __IDynamicResourceCastable<__DynamicResourceKind.General>
{
    static const DescriptorKind kind = DescriptorKind.AccelerationStructure;
    static const DescriptorAccess descriptorAccess = DescriptorAccess.Read;
    typealias Handle = DescriptorHandle<This>;
    __implicit_conversion(1) __init(__DynamicResource res);
    [require(cpp_cuda_glsl_hlsl_metal_spirv_wgsl, descriptor_handle)] [ForceInline] __implicit_conversion(10) __init(DescriptorHandle<This> bindless) { this = getDescriptorFromHandle(bindless); }
    [require(glsl_hlsl_spirv_wgsl, descriptor_handle)] [ForceInline] __implicit_conversion(10) __init(UntypedResourceHandle h) { this = getDescriptorFromExplicitHeapIndex<This>(uint2(__getUntypedResourceHandleIndex(h), 0)); }
}

// What a triangle gives as hit attributes.
[require(cpp_cuda_glsl_hlsl_spirv, raytracing)]
struct BuiltInTriangleIntersectionAttributes
{
    float2 barycentrics;
}

// The stages.

[require(MOST, raytracing_raygen_closesthit_miss_callable)] void CallShader<Payload>(uint shaderIndex, inout Payload payload);

[require(MOST, raytracing_raygen_closesthit_miss)]
void TraceRay<payload_t>(RaytracingAccelerationStructure AccelerationStructure, uint RayFlags, uint InstanceInclusionMask, uint RayContributionToHitGroupIndex, uint MultiplierForGeometryContributionToHitGroupIndex, uint MissShaderIndex, RayDesc Ray, inout payload_t Payload);
[require(glsl_spirv, raytracing_motionblur_raygen_closesthit_miss)]
void TraceMotionRay<payload_t>(RaytracingAccelerationStructure AccelerationStructure, uint RayFlags, uint InstanceInclusionMask, uint RayContributionToHitGroupIndex, uint MultiplierForGeometryContributionToHitGroupIndex, uint MissShaderIndex, RayDesc Ray, float CurrentTime, inout payload_t Payload);

[require(MOST, raytracing_intersection)] bool ReportHit<A>(float tHit, uint hitKind, A attributes);
// Only OptiX takes the attributes one by one.
[require(MOST, raytracing_intersection)] [ForceInline]
bool ReportHitOptix<each T : __BuiltinIntegerType>(float tHit, uint hitKind, expand each T attribs) { return ReportHit(tHit, hitKind, makeTuple(expand each attribs)); }
[require(MOST, raytracing_anyhit)] void IgnoreHit();
[require(MOST, raytracing_anyhit)] void AcceptHitAndEndSearch();

#define VALUE(TYPE, NAME, WHAT, NEEDED) [NonUniformReturn] NEEDED TYPE NAME();
#define NEEDS [require(MOST, raytracing_allstages)]
VALUE(uint3, DispatchRaysIndex, "launch_id", NEEDS)
NEEDS uint3 DispatchRaysDimensions();
#undef NEEDS
#define NEEDS [require(MOST, raytracing_anyhit_closesthit_intersection_miss)]
VALUE(float3, WorldRayOrigin, "world_ray_origin", NEEDS)
VALUE(float3, WorldRayDirection, "world_ray_direction", NEEDS)
VALUE(float, RayTMin, "ray_t_min", NEEDS)
VALUE(float, RayTCurrent, "ray_t_current", NEEDS)
NEEDS uint RayFlags();
#undef NEEDS
#define NEEDS [require(MOST, raytracing_anyhit_closesthit_intersection)]
VALUE(uint, InstanceIndex, "instance_index", NEEDS)
VALUE(uint, InstanceID, "instance_custom_index", NEEDS)
VALUE(uint, PrimitiveIndex, "primitive_index", NEEDS)
VALUE(uint, GeometryIndex, "geometry_index", NEEDS)
VALUE(float4x3, ObjectToWorld4x3, "object_to_world", NEEDS)
VALUE(float4x3, WorldToObject4x3, "world_to_object", NEEDS)
VALUE(float3x4, ObjectToWorld3x4, "", NEEDS)
VALUE(float3x4, WorldToObject3x4, "", NEEDS)
#undef NEEDS
[NonUniformReturn] float3x4 ObjectToWorld() { return ObjectToWorld3x4(); }
[NonUniformReturn] float3x4 WorldToObject() { return WorldToObject3x4(); }
VALUE(float3, ObjectRayOrigin, "object_ray_origin", [require(raytracing_object_space_ray)])
VALUE(float3, ObjectRayDirection, "object_ray_direction", [require(raytracing_object_space_ray)])
VALUE(uint, HitKind, "hit_kind", [require(MOST, raytracing_anyhit_closesthit)])
VALUE(float, RayCurrentTime, "ray_time", [require(glsl_spirv, raytracing_motionblur_anyhit_closesthit_intersection_miss)])
VALUE(int, GetClusterID, "cluster_id", [require(MOST, raytracing_anyhit_closesthit)])
#define NEEDS [require(cuda_hlsl_spirv, raytracing_lss)]
VALUE(float4, GetSpherePositionAndRadius, "", NEEDS)
VALUE(float2x4, GetLssPositionsAndRadii, "", NEEDS)
VALUE(bool, IsSphereHit, "is_sphere_hit", NEEDS)
VALUE(bool, IsLssHit, "is_lss_hit", NEEDS)
#undef NEEDS
[require(glsl_spirv, raytracing_position)] float3 HitTriangleVertexPosition(uint index);

static const uint HIT_KIND_TRIANGLE_FRONT_FACE = 254;
static const uint HIT_KIND_TRIANGLE_BACK_FACE = 255;

// The nodes above a hit, which only OptiX lets a shader follow.

enum TRAVERSABLE_TRANSFORM_TYPE : uint
{
    TRAVERSABLE_TRANSFORM_TYPE_NONE = 0,
    TRAVERSABLE_TRANSFORM_TYPE_STATIC = 1,
    TRAVERSABLE_TRANSFORM_TYPE_MATRIX_MOTION = 2,
    TRAVERSABLE_TRANSFORM_TYPE_SRT_MOTION = 3,
    TRAVERSABLE_TRANSFORM_TYPE_INSTANCE = 4,
}
#define NEEDS [require(optix_multilevel_traversal, raytracing_stages)]
[NonUniformReturn] NEEDS TRAVERSABLE_TRANSFORM_TYPE GetTraversableTransformType(uint64_t handle);
[NonUniformReturn] NEEDS uint64_t GetInstanceTraversable(uint64_t ias, uint instIdx);
[NonUniformReturn] NEEDS uint GetTraversableInstanceId(uint64_t handle);
[NonUniformReturn] NEEDS uint64_t GetTraversableChild(uint64_t handle);
[NonUniformReturn] NEEDS float3x4 GetTraversableObjectToWorld(uint64_t handle);
[NonUniformReturn] NEEDS float3x4 GetTraversableWorldToObject(uint64_t handle);
#undef NEEDS
#define NEEDS [require(optix_multilevel_traversal, raytracing_anyhit_closesthit_intersection)]
[NonUniformReturn] NEEDS uint GetTransformListSize();
[NonUniformReturn] NEEDS uint64_t GetTransformListHandle(uint index);
#undef NEEDS

// Queries, with which any stage finds hits by itself.

typealias COMMITTED_STATUS = uint;
static const COMMITTED_STATUS COMMITTED_NOTHING = 0;
static const COMMITTED_STATUS COMMITTED_TRIANGLE_HIT = 1;
static const COMMITTED_STATUS COMMITTED_PROCEDURAL_PRIMITIVE_HIT = 2;
typealias CANDIDATE_TYPE = uint;
static const CANDIDATE_TYPE CANDIDATE_NON_OPAQUE_TRIANGLE = 0;
static const CANDIDATE_TYPE CANDIDATE_PROCEDURAL_PRIMITIVE = 1;
typealias RAYQUERY_FLAG = uint;
static const RAYQUERY_FLAG RAYQUERY_FLAG_NONE = 0x00;
static const RAYQUERY_FLAG RAYQUERY_FLAG_ALLOW_OPACITY_MICROMAPS = 0x01;

// Every value exists for the candidate that the query stopped at and for the closest hit that was committed.
#define GET(TYPE, NAME, WHAT, NEEDED) [NonUniformReturn] NEEDED TYPE NAME();
#define GET_BOTH(TYPE, NAME, WHAT, NEEDED) \
    GET(TYPE, Candidate##NAME, WHAT, NEEDED) \
    GET(TYPE, Committed##NAME, WHAT ".committed", NEEDED)
#define NEEDS [require(FOUR, rayquery)]

[__magic("ray_query")] [__NonCopyableType]
struct RayQuery<let rayFlagsGeneric : RAY_FLAG = RAY_FLAG_NONE>
{
    __init();
    [mutating] NEEDS void TraceRayInline(RaytracingAccelerationStructure accelerationStructure, RAY_FLAG rayFlags, uint instanceInclusionMask, RayDesc ray);
    [mutating] NEEDS bool Proceed();
    [mutating] NEEDS void Abort();
    [mutating] NEEDS void CommitNonOpaqueTriangleHit();
    [mutating] NEEDS void CommitProceduralPrimitiveHit(float t);

    GET(CANDIDATE_TYPE, CandidateType, "type", NEEDS)
    GET(COMMITTED_STATUS, CommittedStatus, "type.committed", NEEDS)
    GET(bool, CandidateProceduralPrimitiveNonOpaque, "", NEEDS)
    GET(float, CandidateTriangleRayT, "t", NEEDS)
    GET(float, CommittedRayT, "t.committed", NEEDS)
    GET_BOTH(uint, InstanceIndex, "instance_index", NEEDS)
    GET_BOTH(uint, InstanceID, "instance_custom_index", NEEDS)
    GET_BOTH(uint, PrimitiveIndex, "primitive_index", NEEDS)
    GET_BOTH(uint, GeometryIndex, "geometry_index", NEEDS)
    GET_BOTH(uint, InstanceContributionToHitGroupIndex, "record_offset", [require(glsl_hlsl_spirv, rayquery)])
    GET_BOTH(float2, TriangleBarycentrics, "barycentrics", NEEDS)
    GET_BOTH(bool, TriangleFrontFace, "front_face", NEEDS)
    GET_BOTH(float3, ObjectRayOrigin, "object_ray_origin", NEEDS)
    GET_BOTH(float3, ObjectRayDirection, "object_ray_direction", NEEDS)
    GET_BOTH(float4x3, ObjectToWorld4x3, "object_to_world", NEEDS)
    GET_BOTH(float4x3, WorldToObject4x3, "world_to_object", NEEDS)
    GET_BOTH(float3x4, ObjectToWorld3x4, "", NEEDS)
    GET_BOTH(float3x4, WorldToObject3x4, "", NEEDS)

    // The same values by the names that Vulkan gives them.
    GET_BOTH(int, RayInstanceId, "instance_index", [require(THREE, rayquery)])
    GET_BOTH(int, RayInstanceCustomIndex, "instance_custom_index", [require(THREE, rayquery)])
    GET_BOTH(int, RayPrimitiveIndex, "primitive_index", [require(THREE, rayquery)])
    GET_BOTH(int, RayGeometryIndex, "geometry_index", [require(THREE, rayquery)])
    GET_BOTH(uint, RayInstanceShaderBindingTableRecordOffset, "record_offset", [require(glsl_spirv, rayquery)])
    GET_BOTH(float2, RayBarycentrics, "barycentrics", [require(THREE, rayquery)])
    GET_BOTH(bool, RayFrontFace, "front_face", [require(THREE, rayquery)])
    GET_BOTH(float3, RayObjectRayOrigin, "object_ray_origin", [require(THREE, rayquery)])
    GET_BOTH(float3, RayObjectRayDirection, "object_ray_direction", [require(THREE, rayquery)])
    GET_BOTH(float4x3, RayObjectToWorld, "object_to_world", [require(THREE, rayquery)])
    GET_BOTH(float4x3, RayWorldToObject, "world_to_object", [require(THREE, rayquery)])
    GET_BOTH(float3[3], GetIntersectionTriangleVertexPositions, "triangle_positions", [require(glsl, rayquery_position)] [require(spirv, rayquery_position)])

    GET(uint, RayFlags, "ray_flags", NEEDS)
    GET(float3, WorldRayOrigin, "world_ray_origin", NEEDS)
    GET(float3, WorldRayDirection, "world_ray_direction", NEEDS)
    GET(float, RayTMin, "ray_t_min", NEEDS)

    GET_BOTH(int, ClusterID, "cluster_id", [require(glsl_hlsl_spirv, rayquery)])
    GET_BOTH(float4, SphereObjectPositionAndRadiusNV, "", [require(glsl_hlsl_spirv, rayquery_sphere_nv)])
    GET(bool, CandidateIsNonOpaqueSphereNV, "is_sphere", [require(glsl_hlsl_spirv, rayquery_sphere_nv)])
    GET(bool, CommittedIsSphereNV, "is_sphere.committed", [require(glsl_hlsl_spirv, rayquery_sphere_nv)])
    GET_BOTH(float2x4, LssObjectPositionsAndRadiiNV, "", [require(glsl_hlsl_spirv, rayquery_lss_nv)])
    GET_BOTH(float, LssHitParameterNV, "lss_parameter", [require(glsl_hlsl_spirv, rayquery_lss_nv)])
    GET(bool, CandidateIsNonOpaqueLssNV, "is_lss", [require(glsl_hlsl_spirv, rayquery_lss_nv)])
    GET(bool, CommittedIsLssNV, "is_lss.committed", [require(glsl_hlsl_spirv, rayquery_lss_nv)])
}
#undef NEEDS
