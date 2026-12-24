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
struct Sky : rt::IMissShader
{
    typealias Context = Beyond;
    static void invoke(rt::MissInput<Beyond> input) { input.payload.value = 1; }
}
