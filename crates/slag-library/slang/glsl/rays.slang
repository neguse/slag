// Rays: those that a shader follows by itself, and the stages that a ray starts.

typealias accelerationStructureEXT = RaytracingAccelerationStructure;
typealias accelerationStructureNV = RaytracingAccelerationStructure;
typealias rayQueryEXT = RayQuery;

static const uint gl_RayFlagsNoneEXT = 0;
static const uint gl_RayFlagsOpaqueEXT = 1;
static const uint gl_RayFlagsNoOpaqueEXT = 2;
static const uint gl_RayFlagsTerminateOnFirstHitEXT = 4;
static const uint gl_RayFlagsSkipClosestHitShaderEXT = 8;
static const uint gl_RayFlagsCullBackFacingTrianglesEXT = 16;
static const uint gl_RayFlagsCullFrontFacingTrianglesEXT = 32;
static const uint gl_RayFlagsCullOpaqueEXT = 64;
static const uint gl_RayFlagsCullNoOpaqueEXT = 128;
static const uint gl_HitKindFrontFacingTriangleEXT = 0xFE;
static const uint gl_HitKindBackFacingTriangleEXT = 0xFF;
static const uint gl_RayQueryCommittedIntersectionNoneEXT = 0;
static const uint gl_RayQueryCommittedIntersectionTriangleEXT = 1;
static const uint gl_RayQueryCommittedIntersectionGeneratedEXT = 2;
static const uint gl_RayQueryCandidateIntersectionTriangleEXT = 0;
static const uint gl_RayQueryCandidateIntersectionAABBEXT = 1;
static const int gl_ClusterIDNoneNV = -1;

// The ray and the hit for which a shader runs.

#define VALUE(TYPE, NAME, FORM, NEEDED) property TYPE NAME { [NonUniformReturn] NEEDED get { return FORM; } }
#define KHRONOS glsl_spirv
#define THREE glsl_hlsl_spirv
#define MOST cuda_glsl_hlsl_spirv
#define OF_HIT raytracing_anyhit_closesthit_intersection
#define OF_RAY raytracing_anyhit_closesthit_intersection_miss
VALUE(uint3, gl_LaunchIDEXT, DispatchRaysIndex(), [require(MOST, raytracing_allstages)])
VALUE(uint3, gl_LaunchIDNV, DispatchRaysIndex(), [require(KHRONOS, raytracing_allstages)])
VALUE(uint3, gl_LaunchSizeEXT, DispatchRaysDimensions(), [require(MOST, raytracing_allstages)])
VALUE(uint3, gl_LaunchSizeNV, DispatchRaysDimensions(), [require(KHRONOS, raytracing_allstages)])
VALUE(int, gl_InstanceCustomIndexEXT, InstanceID(), [require(MOST, OF_HIT)])
VALUE(int, gl_GeometryIndexEXT, GeometryIndex(), [require(MOST, OF_HIT)])
VALUE(vec3, gl_WorldRayOriginEXT, WorldRayOrigin(), [require(THREE, OF_RAY)])
VALUE(vec3, gl_WorldRayDirectionEXT, WorldRayDirection(), [require(THREE, OF_RAY)])
VALUE(vec3, gl_ObjectRayOriginEXT, ObjectRayOrigin(), [require(THREE, OF_HIT)])
VALUE(vec3, gl_ObjectRayDirectionEXT, ObjectRayDirection(), [require(THREE, OF_HIT)])
VALUE(float, gl_RayTminEXT, RayTMin(), [require(THREE, OF_RAY)])
VALUE(float, gl_RayTmaxEXT, RayTCurrent(), [require(THREE, OF_RAY)])
VALUE(uint, gl_IncomingRayFlagsEXT, RayFlags(), [require(THREE, OF_RAY)])
VALUE(float, gl_HitTEXT, RayTCurrent(), [require(KHRONOS, raytracing_anyhit_closesthit)])
VALUE(uint, gl_HitKindEXT, HitKind(), [require(THREE, raytracing_anyhit_closesthit)])
VALUE(int, gl_ClusterIDNV, GetClusterID(), [require(KHRONOS, raytracing_anyhit_closesthit)])
VALUE(mat4x3, gl_ObjectToWorldEXT, ObjectToWorld4x3(), [require(KHRONOS, OF_HIT)])
VALUE(mat4x3, gl_WorldToObjectEXT, WorldToObject4x3(), [require(KHRONOS, OF_HIT)])
VALUE(mat3x4, gl_ObjectToWorld3x4EXT, ObjectToWorld3x4(), [require(KHRONOS, OF_HIT)])
VALUE(mat3x4, gl_WorldToObject3x4EXT, WorldToObject3x4(), [require(KHRONOS, OF_HIT)])
VALUE(float, gl_CurrentRayTimeNV, RayCurrentTime(), [require(KHRONOS, raytracing_motionblur_anyhit_closesthit_intersection_miss)])

// These two names belong to the stages for triangles too.
in uint __primitive : SV_PrimitiveID;
#define FOR_HIT(NAME, OF_HIT, OTHERWISE) \
    property int NAME \
    { \
        [NonUniformReturn] [require(MOST, raytracing_allstages)] get \
        { \
            __stage_switch \
            { \
            case anyhit: \
            case closesthit: \
            case intersection: return OF_HIT; \
            default: return OTHERWISE; \
            } \
        } \
    }
FOR_HIT(gl_PrimitiveID, PrimitiveIndex(), __primitive)
FOR_HIT(gl_InstanceID, InstanceIndex(), gl_InstanceIndex)

// What a hit shader says. The last two are statements in GLSL, and nothing after them runs.

[__op("report_hit")] [require(KHRONOS, raytracing_intersection)] bool reportIntersectionEXT(float hitT, uint hitKind);
property int terminateRayEXT { [ForceInline] [require(KHRONOS, raytracing_anyhit)] get { AcceptHitAndEndSearch(); return 0; } }
property int ignoreIntersectionEXT { [ForceInline] [require(KHRONOS, raytracing_anyhit)] get { IgnoreHit(); return 0; } }

// Rays and callable shaders. In GLSL a program names the variable that the other shaders get by its number.

[__op("exchanged.ray_payload")] internal Ptr<void> __payload(constexpr int location);
[__op("exchanged.callable_data")] internal Ptr<void> __callableData(constexpr int location);
[__op("exchanged.hit_object_attribute")] internal Ptr<void> __hitAttributes(constexpr int location);

#define SCENE accelerationStructureEXT topLevel, uint rayFlags, uint cullMask, uint sbtRecordOffset, uint sbtRecordStride, uint missIndex
#define RAY vec3 origin, float Tmin, vec3 direction, float Tmax
#define TRACE topLevel, rayFlags, cullMask, sbtRecordOffset, sbtRecordStride, missIndex, origin, Tmin, direction, Tmax
[__op("trace_ray")] internal void __trace(SCENE, RAY, Ptr<void> payload);
[__op("trace_ray")] internal void __trace(SCENE, RAY, Ptr<void> payload, float time);
[__op("call_shader")] internal void __callShader(uint index, Ptr<void> data);
[ForceInline] [require(KHRONOS, raytracing_raygen_closesthit_miss)] void traceRayEXT(SCENE, RAY, constexpr int payload) { __trace(TRACE, __payload(payload)); }
[ForceInline] [require(KHRONOS, raytracing_motionblur_raygen_closesthit_miss)] void traceRayMotionNV(SCENE, RAY, float currentTime, constexpr int payload) { __trace(TRACE, __payload(payload), currentTime); }
[ForceInline] [require(KHRONOS, raytracing_raygen_closesthit_miss_callable)] void executeCallableEXT(uint sbtRecordIndex, int callable) { __callShader(sbtRecordIndex, __callableData(callable)); }

// Hits as values. The older extension has the same functions with other names, and only there can a program make up a hit.

typealias hitObjectEXT = HitObject;
typealias hitObjectNV = HitObject;
extension HitObject
{
    [__op("hit_object.trace")] [mutating] internal void __traceTo(SCENE, RAY, Ptr<void> payload);
    [__op("hit_object.trace")] [mutating] internal void __traceTo(SCENE, RAY, Ptr<void> payload, float time);
#define HIT accelerationStructureEXT topLevel, uint instance, uint geometry, uint primitive, uint kind
    [__op("hit_object.make")] [mutating] internal void __makeFrom(HIT, uint offset, uint stride, RAY, Ptr<void> attributes);
    [__op("hit_object.make")] [mutating] internal void __makeFrom(HIT, uint offset, uint stride, RAY, Ptr<void> attributes, float time);
    [__op("hit_object.make_at")] [mutating] internal void __makeFrom(HIT, uint record, RAY, Ptr<void> attributes);
    [__op("hit_object.make_at")] [mutating] internal void __makeFrom(HIT, uint record, RAY, Ptr<void> attributes, float time);
#undef HIT
    [__op("hit_object.invoke")] internal void __invokeWith(Ptr<void> payload);
    [__op("hit_object.attributes")] internal void __attributesTo(Ptr<void> attributes);
}

#define PLAIN ser_raygen_closesthit_miss
#define MOTION ser_motion_raygen_closesthit_miss
#define FOR(STAGES) [ForceInline] [require(glsl, STAGES)] [require(spirv, STAGES)]
#define NV(STAGES) [ForceInline] [require(KHRONOS, STAGES)]
#define HIT accelerationStructureEXT topLevel, int instanceid, int primitiveid, int geometryindex, uint hitKind
#define MAKE topLevel, instanceid, geometryindex, primitiveid, hitKind
#define RAY_GIVEN origin, Tmin, direction, Tmax
FOR(PLAIN) void hitObjectTraceRayEXT(inout hitObjectEXT hitObject, SCENE, RAY, constexpr int payload) { hitObject.__traceTo(TRACE, __payload(payload)); }
FOR(MOTION) void hitObjectTraceRayMotionEXT(inout hitObjectEXT hitObject, SCENE, RAY, float currentTime, constexpr int payload) { hitObject.__traceTo(TRACE, __payload(payload), currentTime); }
FOR(PLAIN) void hitObjectRecordMissEXT(inout hitObjectEXT hitObject, uint rayFlags, uint missShaderIndex, RAY) { hitObject.__miss(rayFlags, missShaderIndex, RAY_GIVEN); }
FOR(MOTION) void hitObjectRecordMissMotionEXT(inout hitObjectEXT hitObject, uint rayFlags, uint missShaderIndex, RAY, float currentTime) { hitObject.__missMoving(rayFlags, missShaderIndex, RAY_GIVEN, currentTime); }
FOR(PLAIN) void hitObjectRecordEmptyEXT(inout hitObjectEXT hitObject) { hitObject.__empty(); }
FOR(PLAIN) void hitObjectRecordFromQueryEXT(inout hitObjectEXT hitObject, rayQueryEXT rayQuery) { hitObject.__query(rayQuery); }
FOR(ser_raygen) void hitObjectExecuteShaderEXT(hitObjectEXT hitObject, int payload) { hitObject.__invokeWith(__payload(payload)); }
FOR(PLAIN) void hitObjectSetShaderBindingTableRecordIndexEXT(inout hitObjectEXT hitObject, uint sbtRecordIndex) { hitObject.SetShaderTableIndex(sbtRecordIndex); }
FOR(PLAIN) void hitObjectGetAttributesEXT<attr_t>(hitObjectEXT hitObject, out attr_t attributes) { attributes = hitObject.GetAttributes<attr_t>(); }
FOR(ser_position_raygen_closesthit_miss) void hitObjectGetIntersectionTriangleVertexPositionsEXT(hitObjectEXT hitObject, out vec3 positions[3]) { positions = hitObject.GetTriangleVertexPositions(); }

NV(ser_nv_raygen_closesthit_miss) void hitObjectTraceRayNV(inout hitObjectNV hitObject, SCENE, RAY, constexpr int payload) { hitObject.__traceTo(TRACE, __payload(payload)); }
NV(ser_nv_motion_raygen_closesthit_miss) void hitObjectTraceRayMotionNV(inout hitObjectNV hitObject, SCENE, RAY, float currentTime, constexpr int payload) { hitObject.__traceTo(TRACE, __payload(payload), currentTime); }
NV(ser_nv_raygen_closesthit_miss) void hitObjectRecordHitNV(inout hitObjectNV hitObject, HIT, uint sbtRecordOffset, uint sbtRecordStride, RAY, constexpr int attributeLocation) { hitObject.__makeFrom(MAKE, sbtRecordOffset, sbtRecordStride, RAY_GIVEN, __hitAttributes(attributeLocation)); }
NV(ser_nv_motion_raygen_closesthit_miss) void hitObjectRecordHitMotionNV(inout hitObjectNV hitObject, HIT, uint sbtRecordOffset, uint sbtRecordStride, RAY, float currentTime, constexpr int attributeLocation) { hitObject.__makeFrom(MAKE, sbtRecordOffset, sbtRecordStride, RAY_GIVEN, __hitAttributes(attributeLocation), currentTime); }
NV(ser_nv_raygen_closesthit_miss) void hitObjectRecordHitWithIndexNV(inout hitObjectNV hitObject, HIT, uint sbtRecordIndex, RAY, constexpr int attributeLocation) { hitObject.__makeFrom(MAKE, sbtRecordIndex, RAY_GIVEN, __hitAttributes(attributeLocation)); }
NV(ser_nv_motion_raygen_closesthit_miss) void hitObjectRecordHitWithIndexMotionNV(inout hitObjectNV hitObject, HIT, uint sbtRecordIndex, RAY, float currentTime, constexpr int attributeLocation) { hitObject.__makeFrom(MAKE, sbtRecordIndex, RAY_GIVEN, __hitAttributes(attributeLocation), currentTime); }
NV(ser_nv_raygen_closesthit_miss) void hitObjectRecordMissNV(inout hitObjectNV hitObject, uint sbtRecordIndex, RAY) { hitObject.__miss(RAY_FLAG_NONE, sbtRecordIndex, RAY_GIVEN); }
NV(ser_nv_motion_raygen_closesthit_miss) void hitObjectRecordMissMotionNV(inout hitObjectNV hitObject, uint sbtRecordIndex, RAY, float currentTime) { hitObject.__missMoving(RAY_FLAG_NONE, sbtRecordIndex, RAY_GIVEN, currentTime); }
NV(ser_nv_raygen_closesthit_miss) void hitObjectRecordEmptyNV(inout hitObjectNV hitObject) { hitObject.__empty(); }
NV(ser_nv_raygen_closesthit_miss) void hitObjectExecuteShaderNV(inout hitObjectNV hitObject, constexpr int payload) { hitObject.__invokeWith(__payload(payload)); }
NV(ser_nv_raygen_closesthit_miss) void hitObjectGetAttributesNV(inout hitObjectNV hitObject, constexpr int attributeLocation) { hitObject.__attributesTo(__hitAttributes(attributeLocation)); }

#define OF_HIT_OBJECT(TYPE, NAME, VALUE) \
    [NonUniformReturn] FOR(PLAIN) TYPE hitObject##NAME##EXT(hitObjectEXT hitObject) { return hitObject.VALUE(); } \
    [NonUniformReturn] NV(ser_nv_raygen_closesthit_miss) TYPE hitObject##NAME##NV(hitObjectNV hitObject) { return hitObject.VALUE(); }
OF_HIT_OBJECT(bool, IsEmpty, IsNop)
OF_HIT_OBJECT(bool, IsMiss, IsMiss)
OF_HIT_OBJECT(bool, IsHit, IsHit)
[NonUniformReturn] FOR(PLAIN) uint hitObjectGetRayFlagsEXT(hitObjectEXT hitObject) { return hitObject.GetRayFlags(); }
OF_HIT_OBJECT(float, GetRayTMin, __nearest)
OF_HIT_OBJECT(float, GetRayTMax, __distance)
OF_HIT_OBJECT(vec3, GetWorldRayOrigin, __origin)
OF_HIT_OBJECT(vec3, GetWorldRayDirection, __direction)
OF_HIT_OBJECT(vec3, GetObjectRayOrigin, GetObjectRayOrigin)
OF_HIT_OBJECT(vec3, GetObjectRayDirection, GetObjectRayDirection)
OF_HIT_OBJECT(mat4x3, GetObjectToWorld, GetObjectToWorld)
OF_HIT_OBJECT(mat4x3, GetWorldToObject, GetWorldToObject)
OF_HIT_OBJECT(int, GetInstanceId, GetInstanceIndex)
OF_HIT_OBJECT(int, GetInstanceCustomIndex, GetInstanceID)
OF_HIT_OBJECT(int, GetGeometryIndex, GetGeometryIndex)
OF_HIT_OBJECT(int, GetPrimitiveIndex, GetPrimitiveIndex)
OF_HIT_OBJECT(uint, GetHitKind, GetHitKind)
OF_HIT_OBJECT(float, GetCurrentTime, GetCurrentTime)
OF_HIT_OBJECT(uint, GetShaderBindingTableRecordIndex, GetShaderTableIndex)
OF_HIT_OBJECT(uvec2, GetShaderRecordBufferHandle, GetShaderRecordBufferHandle)

// After this the device may run the thread together with others that do similar work. The three longest names do several steps at once.
#define SORT uint coherenceHint, uint numCoherenceHintBitsFromLSB
FOR(ser_raygen) void reorderThreadEXT(SORT) { ReorderThread(coherenceHint, numCoherenceHintBitsFromLSB); }
FOR(ser_raygen) void reorderThreadEXT(hitObjectEXT hitObject) { ReorderThread(hitObject); }
FOR(ser_raygen) void reorderThreadEXT(hitObjectEXT hitObject, SORT) { ReorderThread(hitObject, coherenceHint, numCoherenceHintBitsFromLSB); }
NV(ser_nv_raygen) void reorderThreadNV(uint hint, uint bits) { ReorderThread(hint, bits); }
NV(ser_nv_raygen) void reorderThreadNV(hitObjectNV hitObject) { ReorderThread(hitObject); }
NV(ser_nv_raygen) void reorderThreadNV(hitObjectNV hitObject, uint hint, uint bits) { ReorderThread(hitObject, hint, bits); }
#define SORT_AND_RUN reorderThreadEXT(hitObject, coherenceHint, numCoherenceHintBitsFromLSB); hitObjectExecuteShaderEXT(hitObject, payload);
FOR(ser_raygen) void hitObjectReorderExecuteEXT(hitObjectEXT hitObject, int payload) { reorderThreadEXT(hitObject); hitObjectExecuteShaderEXT(hitObject, payload); }
FOR(ser_raygen) void hitObjectReorderExecuteEXT(hitObjectEXT hitObject, SORT, int payload) { SORT_AND_RUN }
FOR(ser_raygen) void hitObjectTraceReorderExecuteEXT(inout hitObjectEXT hitObject, SCENE, RAY, int payload) { hitObjectTraceRayEXT(hitObject, TRACE, payload); hitObjectReorderExecuteEXT(hitObject, payload); }
FOR(ser_raygen) void hitObjectTraceReorderExecuteEXT(inout hitObjectEXT hitObject, SCENE, RAY, SORT, int payload) { hitObjectTraceRayEXT(hitObject, TRACE, payload); SORT_AND_RUN }
FOR(ser_motion_raygen) void hitObjectTraceMotionReorderExecuteEXT(inout hitObjectEXT hitObject, SCENE, RAY, float currentTime, SORT, int payload) { hitObjectTraceRayMotionEXT(hitObject, TRACE, currentTime, payload); SORT_AND_RUN }

// Queries, with which any stage finds hits by itself.

#define NEEDS [ForceInline] [require(KHRONOS, rayquery)]
NEEDS void rayQueryInitializeEXT(inout rayQueryEXT q, accelerationStructureEXT topLevel, uint rayFlags, uint cullMask, vec3 origin, float tMin, vec3 direction, float tMax) { q.TraceRayInline(topLevel, rayFlags, cullMask, { origin, tMin, direction, tMax }); }
NEEDS bool rayQueryProceedEXT(inout rayQueryEXT q) { return q.Proceed(); }
NEEDS void rayQueryTerminateEXT(inout rayQueryEXT q) { q.Abort(); }
NEEDS void rayQueryGenerateIntersectionEXT(inout rayQueryEXT q, float tHit) { q.CommitProceduralPrimitiveHit(tHit); }
NEEDS void rayQueryConfirmIntersectionEXT(inout rayQueryEXT q) { q.CommitNonOpaqueTriangleHit(); }

#define OF_QUERY(TYPE, NAME, VALUE) [NonUniformReturn] NEEDS TYPE rayQueryGet##NAME##EXT(rayQueryEXT q) { return q.VALUE(); }
OF_QUERY(float, RayTMin, RayTMin)
OF_QUERY(uint, RayFlags, RayFlags)
OF_QUERY(vec3, WorldRayOrigin, WorldRayOrigin)
OF_QUERY(vec3, WorldRayDirection, WorldRayDirection)
// Upstream gives the opposite of what the name says.
OF_QUERY(bool, IntersectionCandidateAABBOpaque, CandidateProceduralPrimitiveNonOpaque)
#define OF_EITHER(TYPE, NAME, CANDIDATE, COMMITTED) \
    [NonUniformReturn] NEEDS TYPE rayQueryGetIntersection##NAME##EXT(rayQueryEXT q, bool committed) \
    { \
        if (committed) \
            return q.COMMITTED(); \
        return q.CANDIDATE(); \
    }
#define OF_BOTH(TYPE, NAME, VALUE) OF_EITHER(TYPE, NAME, Candidate##VALUE, Committed##VALUE)
OF_EITHER(uint, Type, CandidateType, CommittedStatus)
OF_EITHER(float, T, CandidateTriangleRayT, CommittedRayT)
OF_BOTH(int, InstanceCustomIndex, InstanceID)
OF_BOTH(int, InstanceId, InstanceIndex)
OF_BOTH(uint, InstanceShaderBindingTableRecordOffset, InstanceContributionToHitGroupIndex)
OF_BOTH(int, GeometryIndex, GeometryIndex)
OF_BOTH(int, PrimitiveIndex, PrimitiveIndex)
OF_BOTH(vec2, Barycentrics, TriangleBarycentrics)
OF_BOTH(bool, FrontFace, TriangleFrontFace)
OF_BOTH(vec3, ObjectRayDirection, ObjectRayDirection)
OF_BOTH(vec3, ObjectRayOrigin, ObjectRayOrigin)
OF_BOTH(mat4x3, ObjectToWorld, ObjectToWorld4x3)
OF_BOTH(mat4x3, WorldToObject, WorldToObject4x3)
#undef NEEDS
