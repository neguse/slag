// targets: spirv glsl hlsl dxil
// A search whose shaders are named by types, started by ordinary functions.

import slang.raytracing.portable;

struct Color { float4 value; }
struct Lamp { float3 at; float power; }

struct Scene : rt::ITraceContext
{
    typealias AccelerationStructure = rt::AccelerationStructure;
    typealias Motion = rt::NoMotion;
}
struct Surface : rt::IHitContext
{
    typealias TraceContext = Scene;
    typealias Payload = Color;
    typealias Primitive = rt::TrianglePrimitive;
    typealias Record = void;
}
struct Beyond : rt::IPayloadContext
{
    typealias TraceContext = Scene;
    typealias Payload = Color;
    typealias Record = void;
}
struct Light : rt::ICallableContext
{
    typealias TraceContext = Scene;
    typealias CallableData = Lamp;
    typealias Record = void;
}

struct Sky : rt::IMissShader
{
    typealias Context = Beyond;
    static void invoke(rt::MissInput<Beyond> input) { input.payload.value = 1; }
}
struct Solid : rt::IHitGroup
{
    typealias Context = Surface;
    typealias ClosestHit = rt::NoClosestHit<Surface>;
    typealias AnyHit = rt::NoAnyHit<Surface>;
    typealias Intersection = rt::NoIntersection<Surface>;
}
struct Shaders : rt::ITraceProgramSchema
{
    typealias TraceContext = Scene;
    typealias HitGroups = rt::HitGroupList<Solid>;
    typealias MissShaders = rt::MissShaderList<Sky>;
    typealias CallableShaders = rt::EmptyCallableShaderList;
}

rt::AccelerationStructure scene;
rt::TraceProgramDescriptor<Shaders> program;
RWStructuredBuffer<float4> image;

[shader("raygeneration")]
void start()
{
    let at = DispatchRaysIndex().x;
    rt::RayTraversalDesc search = {};
    search.instanceMask = 0xff;
    search.rayFlags = RAY_FLAG_FORCE_OPAQUE;
    search.ray = { float3(at, 0, -1), 0.01, float3(0, 0, 1), 100 };

    rt::RayTracer<Shaders> tracer;
    Color color = { 0 };
    tracer.trace(search, scene, program, color);
    Lamp lamp = { color.value.xyz, 1 };
    tracer.callShader<Light>(2, program, lamp);
    image[at] = color.value * lamp.power;
}
