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
    [require(glsl_spirv)] __init(uint64_t address) { this = __accelerationStructureAt<This>(bit_cast<uint2>(address)); }
}
// The halves of the address, the lower one first. Shaders without numbers of 64 bits can use this too.
[__op("resource_at")] T __accelerationStructureAt<T>(uint2 address);
// For generic code on targets that have no other type of this kind.
[__magic("same_value")] RaytracingAccelerationStructure __onlyAccelerationStructure<T>(T structure);
extension RaytracingAccelerationStructure : __IDynamicResourceCastable<__DynamicResourceKind.General>
{
    static const DescriptorKind kind = DescriptorKind.AccelerationStructure;
    static const DescriptorAccess descriptorAccess = DescriptorAccess.Read;
    typealias Handle = DescriptorHandle<This>;
    [__op("resource_as")] __implicit_conversion(1) __init(__DynamicResource res);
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

[__op("call_shader")] [require(MOST, raytracing_raygen_closesthit_miss_callable)] void CallShader<Payload>(uint shaderIndex, inout Payload payload);

#define SCENE RaytracingAccelerationStructure AccelerationStructure, uint RayFlags, uint InstanceInclusionMask
#define RECORDS uint RayContributionToHitGroupIndex, uint MultiplierForGeometryContributionToHitGroupIndex, uint MissShaderIndex
#define RAY AccelerationStructure, RayFlags, InstanceInclusionMask, RayContributionToHitGroupIndex, MultiplierForGeometryContributionToHitGroupIndex, MissShaderIndex, Ray.Origin, Ray.TMin, Ray.Direction, Ray.TMax
[__op("trace_ray")] internal void __trace_ray<T>(SCENE, RECORDS, float3 origin, float tMin, float3 direction, float tMax, __ref T payload);
[__op("trace_ray")] internal void __trace_moving_ray<T>(SCENE, RECORDS, float3 origin, float tMin, float3 direction, float tMax, __ref T payload, float time);
[require(MOST, raytracing_raygen_closesthit_miss)] [ForceInline]
void TraceRay<payload_t>(SCENE, RECORDS, RayDesc Ray, inout payload_t Payload) { __trace_ray(RAY, Payload); }
[require(glsl_spirv, raytracing_motionblur_raygen_closesthit_miss)] [ForceInline]
void TraceMotionRay<payload_t>(SCENE, RECORDS, RayDesc Ray, float CurrentTime, inout payload_t Payload) { __trace_moving_ray(RAY, Payload, CurrentTime); }
#undef SCENE
#undef RECORDS
#undef RAY

[__op("report_hit")] [require(MOST, raytracing_intersection)] bool ReportHit<A>(float tHit, uint hitKind, A attributes);
// Only OptiX takes the attributes one by one.
[require(MOST, raytracing_intersection)] [ForceInline]
bool ReportHitOptix<each T : __BuiltinIntegerType>(float tHit, uint hitKind, expand each T attribs) { return ReportHit(tHit, hitKind, makeTuple(expand each attribs)); }
[__op("end_hit.ignore")] [require(MOST, raytracing_anyhit)] void IgnoreHit();
[__op("end_hit.accept")] [require(MOST, raytracing_anyhit)] void AcceptHitAndEndSearch();

#define VALUE(TYPE, NAME, WHAT, NEEDED) [__op("ray_get." WHAT)] [NonUniformReturn] NEEDED TYPE NAME();
// The same value in another form.
#define SAME(TYPE, NAME, FORM, NEEDED) [ForceInline] [NonUniformReturn] NEEDED TYPE NAME() { return FORM; }
#define NEEDS [require(MOST, raytracing_allstages)]
VALUE(uint3, DispatchRaysIndex, "launch_index", NEEDS)
[__op("ray_get.launch_size")] NEEDS uint3 DispatchRaysDimensions();
#undef NEEDS
#define NEEDS [require(MOST, raytracing_anyhit_closesthit_intersection_miss)]
VALUE(float3, WorldRayOrigin, "world_origin", NEEDS)
VALUE(float3, WorldRayDirection, "world_direction", NEEDS)
VALUE(float, RayTMin, "min_distance", NEEDS)
VALUE(float, RayTCurrent, "distance", NEEDS)
[__op("ray_get.flags")] NEEDS uint RayFlags();
#undef NEEDS
#define NEEDS [require(MOST, raytracing_anyhit_closesthit_intersection)]
VALUE(uint, InstanceIndex, "instance_index", NEEDS)
VALUE(uint, InstanceID, "instance_id", NEEDS)
VALUE(uint, PrimitiveIndex, "primitive_index", NEEDS)
VALUE(uint, GeometryIndex, "geometry_index", NEEDS)
VALUE(float4x3, ObjectToWorld4x3, "object_to_world", NEEDS)
VALUE(float4x3, WorldToObject4x3, "world_to_object", NEEDS)
SAME(float3x4, ObjectToWorld3x4, transpose(ObjectToWorld4x3()), NEEDS)
SAME(float3x4, WorldToObject3x4, transpose(WorldToObject4x3()), NEEDS)
#undef NEEDS
[NonUniformReturn] float3x4 ObjectToWorld() { return ObjectToWorld3x4(); }
[NonUniformReturn] float3x4 WorldToObject() { return WorldToObject3x4(); }
VALUE(float3, ObjectRayOrigin, "object_origin", [require(raytracing_object_space_ray)])
VALUE(float3, ObjectRayDirection, "object_direction", [require(raytracing_object_space_ray)])
VALUE(uint, HitKind, "hit_kind", [require(MOST, raytracing_anyhit_closesthit)])
VALUE(float, RayCurrentTime, "time", [require(glsl_spirv, raytracing_motionblur_anyhit_closesthit_intersection_miss)])
[__op("ray_get.cluster_id")] internal uint __cluster();
SAME(int, GetClusterID, __cluster(), [require(MOST, raytracing_anyhit_closesthit)])
#define NEEDS [require(cuda_hlsl_spirv, raytracing_lss)]
[__op("ray_get.sphere_position")] internal float3 __sphere();
[__op("ray_get.sphere_radius")] internal float __radius();
[__op("ray_get.swept_positions")] internal float3[2] __ends();
[__op("ray_get.swept_radii")] internal float[2] __radii();
SAME(float4, GetSpherePositionAndRadius, float4(__sphere(), __radius()), NEEDS)
SAME(float2x4, GetLssPositionsAndRadii, __swept(__ends(), __radii()), NEEDS)
VALUE(bool, IsSphereHit, "is_sphere", NEEDS)
VALUE(bool, IsLssHit, "is_swept", NEEDS)
#undef NEEDS
[__op("ray_get.triangle_positions")] internal float3[3] __corners();
[require(glsl_spirv, raytracing_position)] [ForceInline] float3 HitTriangleVertexPosition(uint index) { return __corners()[index]; }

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
#define GET(TYPE, NAME, WHAT, NEEDED) [__op("ray_query_get." WHAT)] [NonUniformReturn] NEEDED TYPE NAME();
#define GET_BOTH(TYPE, NAME, WHAT, NEEDED) \
    GET(TYPE, Candidate##NAME, WHAT, NEEDED) \
    GET(TYPE, Committed##NAME, WHAT ".committed", NEEDED)
#define SAME_BOTH(TYPE, NAME, VALUE, NEEDED) \
    SAME(TYPE, Candidate##NAME, Candidate##VALUE, NEEDED) \
    SAME(TYPE, Committed##NAME, Committed##VALUE, NEEDED)
#define NEEDS [require(FOUR, rayquery)]
#define KHRONOS_NEEDS [require(glsl_spirv, rayquery)]

[__magic("ray_query")] [__NonCopyableType]
struct RayQuery<let rayFlagsGeneric : RAY_FLAG = RAY_FLAG_NONE>
{
    __init() {}
    [mutating] [ForceInline] NEEDS
    void TraceRayInline(RaytracingAccelerationStructure accelerationStructure, RAY_FLAG rayFlags, uint instanceInclusionMask, RayDesc ray)
    {
        __trace(accelerationStructure, rayFlags | rayFlagsGeneric, instanceInclusionMask, ray.Origin, ray.TMin, ray.Direction, ray.TMax);
    }
    [__op("ray_query.trace")] [mutating] internal void __trace(RaytracingAccelerationStructure accelerationStructure, uint flags, uint mask, float3 origin, float tMin, float3 direction, float tMax);
    [__op("ray_query.proceed")] [mutating] NEEDS bool Proceed();
    [__op("ray_query.abort")] [mutating] NEEDS void Abort();
    [__op("ray_query.commit_triangle")] [mutating] NEEDS void CommitNonOpaqueTriangleHit();
    [__op("ray_query.commit_box")] [mutating] NEEDS void CommitProceduralPrimitiveHit(float t);

    GET(CANDIDATE_TYPE, CandidateType, "hit_type", NEEDS)
    GET(COMMITTED_STATUS, CommittedStatus, "hit_type.committed", NEEDS)
    GET(bool, CandidateProceduralPrimitiveNonOpaque, "non_opaque_box", NEEDS)
    GET(float, CandidateTriangleRayT, "distance", NEEDS)
    GET(float, CommittedRayT, "distance.committed", NEEDS)
    GET_BOTH(uint, InstanceIndex, "instance_index", NEEDS)
    GET_BOTH(uint, InstanceID, "instance_id", NEEDS)
    GET_BOTH(uint, PrimitiveIndex, "primitive_index", NEEDS)
    GET_BOTH(uint, GeometryIndex, "geometry_index", NEEDS)
    GET_BOTH(uint, InstanceContributionToHitGroupIndex, "record_offset", [require(glsl_hlsl_spirv, rayquery)])
    GET_BOTH(float2, TriangleBarycentrics, "barycentrics", NEEDS)
    GET_BOTH(bool, TriangleFrontFace, "front_face", NEEDS)
    GET_BOTH(float3, ObjectRayOrigin, "object_origin", NEEDS)
    GET_BOTH(float3, ObjectRayDirection, "object_direction", NEEDS)
    GET_BOTH(float4x3, ObjectToWorld4x3, "object_to_world", NEEDS)
    GET_BOTH(float4x3, WorldToObject4x3, "world_to_object", NEEDS)
    SAME(float3x4, CandidateObjectToWorld3x4, transpose(CandidateObjectToWorld4x3()), NEEDS)
    SAME(float3x4, CommittedObjectToWorld3x4, transpose(CommittedObjectToWorld4x3()), NEEDS)
    SAME(float3x4, CandidateWorldToObject3x4, transpose(CandidateWorldToObject4x3()), NEEDS)
    SAME(float3x4, CommittedWorldToObject3x4, transpose(CommittedWorldToObject4x3()), NEEDS)

    // By the names that Vulkan gives them.
#define NEEDED [require(THREE, rayquery)]
    SAME_BOTH(int, RayInstanceId, InstanceIndex(), NEEDED)
    SAME_BOTH(int, RayInstanceCustomIndex, InstanceID(), NEEDED)
    SAME_BOTH(int, RayPrimitiveIndex, PrimitiveIndex(), NEEDED)
    SAME_BOTH(int, RayGeometryIndex, GeometryIndex(), NEEDED)
    SAME_BOTH(uint, RayInstanceShaderBindingTableRecordOffset, InstanceContributionToHitGroupIndex(), KHRONOS_NEEDS)
    SAME_BOTH(float2, RayBarycentrics, TriangleBarycentrics(), NEEDED)
    SAME_BOTH(bool, RayFrontFace, TriangleFrontFace(), NEEDED)
    SAME_BOTH(float3, RayObjectRayOrigin, ObjectRayOrigin(), NEEDED)
    SAME_BOTH(float3, RayObjectRayDirection, ObjectRayDirection(), NEEDED)
    SAME_BOTH(float4x3, RayObjectToWorld, ObjectToWorld4x3(), NEEDED)
    SAME_BOTH(float4x3, RayWorldToObject, WorldToObject4x3(), NEEDED)
#undef NEEDED
    GET_BOTH(float3[3], GetIntersectionTriangleVertexPositions, "triangle_positions", [require(glsl, rayquery_position)] [require(spirv, rayquery_position)])

    GET(uint, RayFlags, "flags", NEEDS)
    GET(float3, WorldRayOrigin, "world_origin", NEEDS)
    GET(float3, WorldRayDirection, "world_direction", NEEDS)
    GET(float, RayTMin, "min_distance", NEEDS)

#define NEEDED [require(glsl_hlsl_spirv, rayquery)]
    [__op("ray_query_get.cluster_id")] internal uint __candidateCluster();
    [__op("ray_query_get.cluster_id.committed")] internal uint __committedCluster();
    SAME(int, CandidateClusterID, __candidateCluster(), NEEDED)
    SAME(int, CommittedClusterID, __committedCluster(), NEEDED)
#undef NEEDED

    // Geometry that only one vendor has: spheres, and spheres on their way from one point to another.
#define NEEDED [require(glsl_hlsl_spirv, rayquery_sphere_nv)]
    [__op("ray_query_get.sphere_position")] internal float3 __candidateSphere();
    [__op("ray_query_get.sphere_position.committed")] internal float3 __committedSphere();
    [__op("ray_query_get.sphere_radius")] internal float __candidateRadius();
    [__op("ray_query_get.sphere_radius.committed")] internal float __committedRadius();
    SAME(float4, CandidateSphereObjectPositionAndRadiusNV, float4(__candidateSphere(), __candidateRadius()), NEEDED)
    SAME(float4, CommittedSphereObjectPositionAndRadiusNV, float4(__committedSphere(), __committedRadius()), NEEDED)
    GET(bool, CandidateIsNonOpaqueSphereNV, "is_sphere", NEEDED)
    GET(bool, CommittedIsSphereNV, "is_sphere.committed", NEEDED)
#undef NEEDED
#define NEEDED [require(glsl_hlsl_spirv, rayquery_lss_nv)]
    [__op("ray_query_get.swept_positions")] internal float3[2] __candidateEnds();
    [__op("ray_query_get.swept_positions.committed")] internal float3[2] __committedEnds();
    [__op("ray_query_get.swept_radii")] internal float[2] __candidateRadii();
    [__op("ray_query_get.swept_radii.committed")] internal float[2] __committedRadii();
    SAME(float2x4, CandidateLssObjectPositionsAndRadiiNV, __swept(__candidateEnds(), __candidateRadii()), NEEDED)
    SAME(float2x4, CommittedLssObjectPositionsAndRadiiNV, __swept(__committedEnds(), __committedRadii()), NEEDED)
    GET_BOTH(float, LssHitParameterNV, "swept_parameter", NEEDED)
    GET(bool, CandidateIsNonOpaqueLssNV, "is_swept", NEEDED)
    GET(bool, CommittedIsLssNV, "is_swept.committed", NEEDED)
#undef NEEDED
}
#undef NEEDS

internal float2x4 __swept(float3[2] ends, float[2] radii) { return float2x4(float4(ends[0], radii[0]), float4(ends[1], radii[1])); }
