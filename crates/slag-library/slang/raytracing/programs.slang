// The shaders of the module `slang.raytracing.portable`, the tables of them, and the traces that use such a table.

namespace rt
{

// A type that conforms to one of these is a shader. Its `invoke` is what the device calls.
[require(closesthit)] [KnownBuiltin("RayTracingClosestHitShader")]
public interface IClosestHitShader
{
    associatedtype Context : IHitContext;
    static void invoke(in ClosestHitInput<Context> input);
}
[require(anyhit)] [KnownBuiltin("RayTracingAnyHitShader")]
public interface IAnyHitShader
{
    associatedtype Context : IHitContext;
    static void invoke(in AnyHitInput<Context> input);
}
[sealed]
public interface IIntersectionStage
{
    associatedtype Context : IHitContext;
}
[require(intersection)] [KnownBuiltin("RayTracingIntersectionShader")]
public interface IIntersectionShader : IIntersectionStage
{
    __constraint Context.Primitive : ICustomIntersectionPrimitive;
    static void invoke(in IntersectionInput<Context> input);
}
[require(miss)] [KnownBuiltin("RayTracingMissShader")]
public interface IMissShader
{
    associatedtype Context : IPayloadContext;
    static void invoke(in MissInput<Context> input);
}
[require(callable)] [KnownBuiltin("RayTracingCallableShader")]
public interface ICallableShader
{
    associatedtype Context : ICallableContext;
    static void invoke(in CallableInput<Context> input);
}

// These stand for a shader that a group does not have.
public struct NoClosestHit<C> : IClosestHitShader
    where C : IHitContext
{
    public typealias Context = C;
    public static void invoke(in ClosestHitInput<C> input) {}
}
public struct NoAnyHit<C> : IAnyHitShader
    where C : IHitContext
{
    public typealias Context = C;
    public static void invoke(in AnyHitInput<C> input) {}
}
public struct NoIntersection<C> : IIntersectionStage
    where C : IHitContext
    where C.Primitive : IBuiltinIntersectionPrimitive
{
    public typealias Context = C;
}

public interface IHitGroup
{
    associatedtype Context : IHitContext;
    associatedtype ClosestHit : IClosestHitShader;
    associatedtype AnyHit : IAnyHitShader;
    associatedtype Intersection : IIntersectionStage;
    __constraint ClosestHit.Context == Context;
    __constraint AnyHit.Context == Context;
    __constraint Intersection.Context == Context;
}

[sealed]
public interface IHitGroupList
{
    static const int count;
}
[sealed]
public interface IMissShaderList
{
    static const int count;
}
[sealed]
public interface ICallableShaderList
{
    static const int count;
}
public struct HitGroupList<each Group> : IHitGroupList
    where expand each Group : IHitGroup
{
    public static const int count = countof(Group);
}
public struct MissShaderList<each Shader> : IMissShaderList
    where expand each Shader : IMissShader
{
    public static const int count = countof(Shader);
}
public struct CallableShaderList<each Shader> : ICallableShaderList
    where expand each Shader : ICallableShader
{
    public static const int count = countof(Shader);
}
public typealias EmptyHitGroupList = HitGroupList<>;
public typealias EmptyMissShaderList = MissShaderList<>;
public typealias EmptyCallableShaderList = CallableShaderList<>;

// All shaders that a trace can reach.
public interface ITraceProgramSchema
{
    associatedtype TraceContext : ITraceContext;
    [KnownBuiltin("RayTracingProgramHitGroups")] associatedtype HitGroups : IHitGroupList;
    [KnownBuiltin("RayTracingProgramMissShaders")] associatedtype MissShaders : IMissShaderList;
    [KnownBuiltin("RayTracingProgramCallableShaders")] associatedtype CallableShaders : ICallableShaderList;
}

// The table of the host. Direct3D and Vulkan give it to the device and not to the shader, so it takes no binding there.
[KnownBuiltin("RayTracingProgramDescriptor")]
public struct TraceProgramDescriptor<Schema>
    where Schema : ITraceProgramSchema
{}

internal struct EmptyTracePayload {}

[require(metal, portable_raytracing_trace)]
internal void __metalTraceRay<Schema, Payload>(
    Schema.TraceContext.AccelerationStructure accelerationStructure, TraceProgramDescriptor<Schema> descriptor,
    uint rayFlags, uint instanceMask, uint sbtOffset, uint sbtStride, uint missIndex,
    float3 rayOrigin, float rayTMin, float3 rayDirection, float rayTMax, inout Payload payload)
    where Schema : ITraceProgramSchema
    where Schema.TraceContext.Motion == NoMotion;
[require(metallib_2_4, portable_raytracing_trace)]
internal void __metalTraceRayMotion<Schema, Payload>(
    Schema.TraceContext.AccelerationStructure accelerationStructure, TraceProgramDescriptor<Schema> descriptor,
    uint rayFlags, uint instanceMask, uint sbtOffset, uint sbtStride, uint missIndex,
    float3 rayOrigin, float rayTMin, float3 rayDirection, float rayTMax, inout Payload payload, float time)
    where Schema : ITraceProgramSchema
    where Schema.TraceContext.Motion : IEnabledRayMotion;

public struct RayTracer<Schema>
    where Schema : ITraceProgramSchema
{}

#define WITHOUT_PAYLOAD \
    [ForceInline] \
    public void trace(RayTraversalDesc desc, Schema.TraceContext.AccelerationStructure accelerationStructure, TraceProgramDescriptor<Schema> descriptor) \
    { \
        EmptyTracePayload payload = {}; \
        trace(desc, accelerationStructure, descriptor, payload); \
    }
#define FOR_METAL \
    accelerationStructure, descriptor, desc.rayFlags, desc.instanceMask, desc.sbtOffset, desc.sbtStride, desc.missIndex, \
    desc.ray.Origin, desc.ray.TMin, desc.ray.Direction, desc.ray.TMax, payload
#define FOR_OTHERS \
    __onlyAccelerationStructure(accelerationStructure), desc.rayFlags, desc.instanceMask, desc.sbtOffset, desc.sbtStride, desc.missIndex, desc.ray

[require(portable_raytracing_trace)]
public extension<Schema> RayTracer<Schema>
    where Schema : ITraceProgramSchema
    where Schema.TraceContext.Motion == NoMotion
{
    WITHOUT_PAYLOAD
    [ForceInline]
    public void trace<Payload>(RayTraversalDesc desc, Schema.TraceContext.AccelerationStructure accelerationStructure, TraceProgramDescriptor<Schema> descriptor, inout Payload payload)
    {
        __target_switch
        {
        case metal: __metalTraceRay<Schema, Payload>(FOR_METAL); break;
        default: TraceRay(FOR_OTHERS, payload);
        }
    }
}
[require(portable_raytracing_trace, portable_raytracing_instance_motion)]
public extension<Schema> RayTracer<Schema>
    where Schema : ITraceProgramSchema
    where Schema.TraceContext.Motion : IEnabledRayMotion
{
    WITHOUT_PAYLOAD
    [ForceInline]
    public void trace<Payload>(RayTraversalDesc desc, Schema.TraceContext.AccelerationStructure accelerationStructure, TraceProgramDescriptor<Schema> descriptor, inout Payload payload)
    {
        __target_switch
        {
        case metal: __metalTraceRayMotion<Schema, Payload>(FOR_METAL, desc.time); break;
        case cuda: static_assert(false, "CUDA structural ray-tracing motion is not implemented"); break;
        case glsl:
        case spirv: TraceMotionRay(FOR_OTHERS, desc.time, payload);
        default: break;
        }
    }
}
[require(portable_raytracing_call_shader)]
public extension<Schema> RayTracer<Schema>
    where Schema : ITraceProgramSchema
{
    [ForceInline]
    public void callShader<CallableContext>(uint callableIndex, TraceProgramDescriptor<Schema> descriptor, inout CallableContext.CallableData data)
        where CallableContext : ICallableContext
        where CallableContext.TraceContext == Schema.TraceContext
    {
        __target_switch
        {
        case metal: static_assert(false, "Metal structural ray-tracing callable dispatch requires compiler synthesis"); break;
        default: CallShader(callableIndex, data);
        }
    }
}

}
