// The module `slang.raytracing.portable`: shaders of ray tracing as types, and tables of shaders that a trace names by its type.
//
// Declarations and bodies are those of upstream.
// Upstream has no code for the shaders themselves yet, and none for Metal.

[ExperimentalModule]
module portable;

namespace rt
{

// What moves while a ray is on its way.
[sealed] public interface IRayMotion {}
[sealed] public interface IEnabledRayMotion : IRayMotion {}
public struct NoMotion : IRayMotion {}
[require(metallib_2_4)] public struct PrimitiveMotion : IEnabledRayMotion {}
[require(portable_raytracing_instance_motion)] public struct InstanceMotion : IEnabledRayMotion {}
[require(metallib_2_4)] public struct PrimitiveAndInstanceMotion : IEnabledRayMotion {}

public typealias RayDesc = RayDesc;

// The operands of a trace.
public struct RayTraversalDesc
{
    public RayDesc ray;
    // Only a trace with motion reads the time.
    public float time;
    public RAY_FLAG rayFlags;
    public uint instanceMask;
    public uint sbtOffset;
    public uint sbtStride;
    public uint missIndex;
}

// What rays can hit.
[sealed] public interface IAccelerationStructure {}
public extension RaytracingAccelerationStructure : IAccelerationStructure {}
public typealias AccelerationStructure = RaytracingAccelerationStructure;

[sealed]
internal interface IMultiLevelAccelerationStructure : IAccelerationStructure
{
    static const uint levelCount;
}
// `maxLevelCount` counts the structure of the primitives too, so a hit is in at most one instance less.
[__magic("accel")] [require(metal)]
public struct MultiLevelAccelerationStructure<let maxLevelCount : int> : IMultiLevelAccelerationStructure
{
    public static const uint levelCount = maxLevelCount;
}

// What a shader learns about a hit. These have no data, their properties ask the device.
public struct TriangleData
{
    [require(anyhit_closesthit)] public property float2 barycentricCoord { get; }
    [require(anyhit_closesthit)]
    public property bool frontFacing
    {
        get
        {
            __target_switch
            {
            case hlsl:
            case glsl:
            case spirv:
            case cuda: return HitKind() == HIT_KIND_TRIANGLE_FRONT_FACE;
            case metal:
                static_assert(false, "Metal structural ray-tracing frontFacing requires compiler synthesis");
                return false;
            }
        }
    }
}
[require(metallib_3_1)]
public struct CurveData
{
    public property float parameter { get; }
}

[sealed]
public interface IIntersectionPrimitive
{
    associatedtype Attributes;
}
[sealed] public interface IBuiltinIntersectionPrimitive : IIntersectionPrimitive {}
[sealed] public interface ICustomIntersectionPrimitive : IIntersectionPrimitive {}
public struct TrianglePrimitive : IBuiltinIntersectionPrimitive
{
    public typealias Attributes = TriangleData;
}
[require(metallib_3_1)]
public struct CurvePrimitive : IBuiltinIntersectionPrimitive
{
    public typealias Attributes = CurveData;
}
public struct BoundingBoxPrimitive<CustomAttributes> : ICustomIntersectionPrimitive
{
    public typealias Attributes = CustomAttributes;
}

// What shaders have in common that belong to the same trace.
public interface ITraceContext
{
    associatedtype AccelerationStructure : IAccelerationStructure;
    associatedtype Motion : IRayMotion;
}
public interface IStageContext
{
    associatedtype TraceContext : ITraceContext;
    // The data next to the shader in the table of the host, or `void`.
    associatedtype Record;
}
public interface IPayloadContext : IStageContext
{
    associatedtype Payload;
}
public interface IHitContext : IPayloadContext
{
    associatedtype Primitive : IIntersectionPrimitive;
}
public interface ICallableContext : IStageContext
{
    associatedtype CallableData;
}

}
