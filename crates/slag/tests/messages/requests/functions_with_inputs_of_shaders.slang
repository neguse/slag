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
[shader("miss")]
void sky(rt::MissInput<Beyond> input) { input.payload.value = 1; }
