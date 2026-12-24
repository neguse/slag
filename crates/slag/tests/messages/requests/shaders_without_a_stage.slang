import slang.raytracing.portable;

struct Color { float4 value; }
struct Scene : rt::ITraceContext
{
    typealias AccelerationStructure = rt::AccelerationStructure;
    typealias Motion = rt::NoMotion;
}
struct Beyond : rt::IPayloadContext
{
    typealias TraceContext = Scene;
    typealias Payload = Color;
    typealias Record = void;
}
struct Surface : rt::IHitContext
{
    typealias TraceContext = Scene;
    typealias Payload = Color;
    typealias Primitive = rt::TrianglePrimitive;
    typealias Record = void;
}
struct Both : rt::IClosestHitShader, rt::IAnyHitShader
{
    typealias Context = Surface;
    static void invoke(rt::ClosestHitInput<Surface> input) { }
    static void invoke(rt::AnyHitInput<Surface> input) { }
}
