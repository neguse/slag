// What a shader of the module `slang.raytracing.portable` gets instead of parameters.
//
// An input has no data. A copy of it means the same call of the shader.

namespace rt
{

// `NAME` is the word that upstream's message uses.
#define FROM_DEVICE(TYPE, FUNCTION, NAME, OTHERS, VALUE) \
    [ForceInline] \
    internal TYPE FUNCTION() \
    { \
        __target_switch \
        { \
        OTHERS \
        case glsl: \
        case spirv: return VALUE; \
        case metal: \
            static_assert(false, "Metal structural ray-tracing " NAME " requires compiler synthesis"); \
            return {}; \
        } \
    }
#define D3D_AND_CUDA case hlsl: case cuda:
#define D3D \
    case cuda: \
        static_assert(false, "CUDA structural ray-tracing geometryIndex is not implemented"); \
        return {}; \
    case hlsl:
#define NO_D3D \
    case cuda: \
        static_assert(false, "CUDA structural ray-tracing time is not implemented"); \
        return {};

FROM_DEVICE(float, getStageInputMinDistance, "minDistance", D3D_AND_CUDA, RayTMin())
FROM_DEVICE(float, getStageInputCurrentDistance, "distance", D3D_AND_CUDA, RayTCurrent())
FROM_DEVICE(uint, getStageInputHitKind, "hitKind", D3D_AND_CUDA, HitKind())
FROM_DEVICE(uint, getStageInputRayFlags, "rayFlags", D3D_AND_CUDA, RayFlags())
FROM_DEVICE(uint, getStageInputPrimitiveIndex, "primitiveIndex", D3D_AND_CUDA, PrimitiveIndex())
FROM_DEVICE(uint, getStageInputGeometryIndex, "geometryIndex", D3D, GeometryIndex())
FROM_DEVICE(float3, getStageInputWorldSpaceOrigin, "worldSpaceOrigin", D3D_AND_CUDA, WorldRayOrigin())
FROM_DEVICE(float3, getStageInputWorldSpaceDirection, "worldSpaceDirection", D3D_AND_CUDA, WorldRayDirection())
FROM_DEVICE(uint3, getStageInputDispatchRaysIndex, "dispatchRaysIndex", D3D_AND_CUDA, DispatchRaysIndex())
FROM_DEVICE(uint3, getStageInputDispatchRaysDimensions, "dispatchRaysDimensions", D3D_AND_CUDA, DispatchRaysDimensions())
FROM_DEVICE(float, getStageInputRayTime, "time", NO_D3D, RayCurrentTime())
FROM_DEVICE(uint, getStageInputInstanceIndex, "instanceIndex", D3D_AND_CUDA, InstanceIndex())
FROM_DEVICE(uint, getStageInputInstanceID, "instanceID", D3D_AND_CUDA, InstanceID())
FROM_DEVICE(float4x3, getStageInputObjectToWorld, "objectToWorld", D3D_AND_CUDA, ObjectToWorld4x3())
FROM_DEVICE(float4x3, getStageInputWorldToObject, "worldToObject", D3D_AND_CUDA, WorldToObject4x3())

#define ONLY_METAL(FUNCTION, NAME, ...) \
    [require(metal)] [ForceInline] \
    internal uint FUNCTION(__VA_ARGS__) \
    { \
        static_assert(false, "Metal structural ray-tracing " NAME " requires compiler synthesis"); \
        return 0; \
    }
ONLY_METAL(getStageInputInstanceCount, "instanceCount")
ONLY_METAL(getStageInputInstanceIndexAtLevel, "getInstanceIndex", uint level)
ONLY_METAL(getStageInputInstanceIDAtLevel, "getInstanceID", uint level)

// OptiX has no ray in the space of the object for the shader of the closest hit.
[ForceInline]
internal RayDesc getStageInputCandidateObjectSpaceRay()
{
    __target_switch
    {
    case hlsl:
    case glsl:
    case spirv:
    case cuda: return { ObjectRayOrigin(), RayTMin(), ObjectRayDirection(), RayTCurrent() };
    case metal:
        static_assert(false, "Metal structural ray-tracing objectSpaceRay requires compiler synthesis");
        return {};
    }
}
[ForceInline]
internal RayDesc getStageInputClosestHitObjectSpaceRay()
{
    __target_switch
    {
    case hlsl:
    case glsl:
    case spirv: return { ObjectRayOrigin(), RayTMin(), ObjectRayDirection(), RayTCurrent() };
    case cuda:
        let worldToObject = WorldToObject3x4();
        return { mul(worldToObject, float4(WorldRayOrigin(), 1.0)), RayTMin(), mul(worldToObject, float4(WorldRayDirection(), 0.0)), RayTCurrent() };
    case metal:
        static_assert(false, "Metal structural ray-tracing objectSpaceRay requires compiler synthesis");
        return {};
    }
}

#define GET(TYPE, NAME, FUNCTION) public property TYPE NAME { get { return FUNCTION(); } }

// What the three shaders of a hit can ask.
internal interface ICommonHitInput {}
public extension<Input : ICommonHitInput> Input
{
    GET(float, minDistance, getStageInputMinDistance)
    GET(uint, rayFlags, getStageInputRayFlags)
    GET(uint, primitiveIndex, getStageInputPrimitiveIndex)
    GET(uint, geometryIndex, getStageInputGeometryIndex)
    GET(float3, worldSpaceOrigin, getStageInputWorldSpaceOrigin)
    GET(float3, worldSpaceDirection, getStageInputWorldSpaceDirection)
    GET(float4x3, objectToWorld, getStageInputObjectToWorld)
    GET(float4x3, worldToObject, getStageInputWorldToObject)
    GET(uint3, dispatchRaysIndex, getStageInputDispatchRaysIndex)
    GET(uint3, dispatchRaysDimensions, getStageInputDispatchRaysDimensions)
}

// Only the device gives an input to a shader, so no program makes one.
#define NOBODY_MAKES_IT private __init() {}

#define WITH_TIME(INPUT, CONTEXT) \
    public extension<Context> INPUT<Context> \
        where Context : CONTEXT \
        where Context.TraceContext.Motion : IEnabledRayMotion \
    { \
        GET(float, time, getStageInputRayTime) \
    }
#define IN_ONE_INSTANCE(INPUT, ...) \
    public extension<Context> INPUT<Context> \
        where Context : IHitContext \
        where Context.TraceContext.AccelerationStructure == AccelerationStructure \
    { \
        GET(uint, instanceIndex, getStageInputInstanceIndex) \
        GET(uint, instanceID, getStageInputInstanceID) \
        __VA_ARGS__ \
    }
#define IN_SEVERAL_INSTANCES(INPUT) \
    [require(metal)] \
    public extension<Context> INPUT<Context> \
        where Context : IHitContext \
        where Context.TraceContext.AccelerationStructure : IMultiLevelAccelerationStructure \
    { \
        public static const uint maxInstanceCount = Context.TraceContext.AccelerationStructure.levelCount - 1; \
        GET(uint, instanceCount, getStageInputInstanceCount) \
        public uint getInstanceIndex(uint level) { return getStageInputInstanceIndexAtLevel(level); } \
        public uint getInstanceID(uint level) { return getStageInputInstanceIDAtLevel(level); } \
    }

[require(closesthit)] [KnownBuiltin("RayTracingClosestHitInput")]
public struct ClosestHitInput<Context> : ICommonHitInput
    where Context : IHitContext
{
    NOBODY_MAKES_IT
    public property Context.Payload payload { [nonmutating] ref; }
    public property Context.Record record { get; }
    public property Context.Primitive.Attributes attributes { get; }
    GET(float, distance, getStageInputCurrentDistance)
    GET(uint, hitKind, getStageInputHitKind)
}
WITH_TIME(ClosestHitInput, IHitContext)
IN_ONE_INSTANCE(ClosestHitInput, GET(RayDesc, objectSpaceRay, getStageInputClosestHitObjectSpaceRay))
IN_SEVERAL_INSTANCES(ClosestHitInput)

#define DECIDE(NAME, FUNCTION) \
    public void NAME() \
    { \
        __target_switch \
        { \
        case hlsl: \
        case glsl: \
        case spirv: \
        case cuda: FUNCTION(); break; \
        case metal: \
            static_assert(false, "Metal structural ray-tracing " #NAME " requires compiler synthesis"); \
            break; \
        } \
    }

[require(anyhit)] [KnownBuiltin("RayTracingAnyHitInput")]
public struct AnyHitInput<Context> : ICommonHitInput
    where Context : IHitContext
{
    NOBODY_MAKES_IT
    public property Context.Payload payload { [nonmutating] ref; }
    public property Context.Record record { get; }
    public property Context.Primitive.Attributes attributes { get; }
    GET(float, distance, getStageInputCurrentDistance)
    GET(uint, hitKind, getStageInputHitKind)
    DECIDE(ignoreHit, IgnoreHit)
    DECIDE(acceptHitAndEndSearch, AcceptHitAndEndSearch)
}
WITH_TIME(AnyHitInput, IHitContext)
IN_ONE_INSTANCE(AnyHitInput, GET(RayDesc, objectSpaceRay, getStageInputCandidateObjectSpaceRay))
IN_SEVERAL_INSTANCES(AnyHitInput)

#define REPORT(KIND) \
    { \
        __target_switch \
        { \
        case hlsl: \
        case glsl: \
        case spirv: \
        case cuda: return ReportHit(distance, KIND, attributes); \
        case metal: \
            static_assert(false, "Metal structural ray-tracing reportHit requires compiler synthesis"); \
            return false; \
        } \
    }

[require(intersection)] [KnownBuiltin("RayTracingIntersectionInput")]
public struct IntersectionInput<Context> : ICommonHitInput
    where Context : IHitContext
{
    NOBODY_MAKES_IT
    // The other targets have no payload in this stage.
    [require(intersection, cuda)] [require(intersection, metal)]
    public property Context.Payload payload { [nonmutating] ref; }
    public property Context.Record record { get; }
    GET(RayDesc, objectSpaceRay, getStageInputCandidateObjectSpaceRay)
    public bool reportHit(float distance, Context.Primitive.Attributes attributes) REPORT(0)
    public bool reportHit(float distance, uint hitKind, Context.Primitive.Attributes attributes) REPORT(hitKind)
}
WITH_TIME(IntersectionInput, IHitContext)
IN_ONE_INSTANCE(IntersectionInput)
IN_SEVERAL_INSTANCES(IntersectionInput)

[require(miss)] [KnownBuiltin("RayTracingMissInput")]
public struct MissInput<Context>
    where Context : IPayloadContext
{
    NOBODY_MAKES_IT
    public property Context.Payload payload { [nonmutating] ref; }
    public property Context.Record record { get; }
    GET(float, minDistance, getStageInputMinDistance)
    GET(float, distance, getStageInputCurrentDistance)
    GET(uint, rayFlags, getStageInputRayFlags)
    GET(float3, worldSpaceOrigin, getStageInputWorldSpaceOrigin)
    GET(float3, worldSpaceDirection, getStageInputWorldSpaceDirection)
    GET(uint3, dispatchRaysIndex, getStageInputDispatchRaysIndex)
    GET(uint3, dispatchRaysDimensions, getStageInputDispatchRaysDimensions)
}
WITH_TIME(MissInput, IPayloadContext)

[require(callable)] [KnownBuiltin("RayTracingCallableInput")]
public struct CallableInput<Context>
    where Context : ICallableContext
{
    NOBODY_MAKES_IT
    public property Context.CallableData data { [nonmutating] ref; }
    public property Context.Record record { get; }
    GET(uint3, dispatchRaysIndex, getStageInputDispatchRaysIndex)
    GET(uint3, dispatchRaysDimensions, getStageInputDispatchRaysDimensions)
}

}
