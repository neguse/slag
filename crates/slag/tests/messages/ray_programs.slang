// Types that stand for shaders of ray tracing, where they break the rules of the module.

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
struct Other : rt::IHitContext
{
    typealias TraceContext = Scene;
    typealias Payload = Color;
    typealias Primitive = rt::TrianglePrimitive;
    typealias Record = void;
}
struct Sky : rt::IMissShader
{
    typealias Context = Beyond;
    static void invoke(rt::MissInput<Beyond> input) {}
}

// The module decides which motions there are.
struct Wobble : rt::IRayMotion {}

// A shader is a struct of the program.
extension float : rt::IMissShader
{
    typealias Context = Beyond;
    static void invoke(rt::MissInput<Beyond> input) {}
}

// All shaders of a group are about the same hit.
struct Mixed : rt::IHitGroup
{
    typealias Context = Surface;
    typealias ClosestHit = rt::NoClosestHit<Other>;
    typealias AnyHit = rt::NoAnyHit<Surface>;
    typealias Intersection = rt::NoIntersection<Surface>;
}

// The place in the list is the number of a shader, so each is there once.
struct Twice : rt::ITraceProgramSchema
{
    typealias TraceContext = Scene;
    typealias HitGroups = rt::EmptyHitGroupList;
    typealias MissShaders = rt::MissShaderList<Sky, Sky>;
    typealias CallableShaders = rt::EmptyCallableShaderList;
}
struct Shaders : rt::ITraceProgramSchema
{
    typealias TraceContext = Scene;
    typealias HitGroups = rt::EmptyHitGroupList;
    typealias MissShaders = rt::MissShaderList<Sky>;
    typealias CallableShaders = rt::EmptyCallableShaderList;
}

// The device gives the input to a shader, so nobody else can make or keep one.
struct Keeper { rt::MissInput<Beyond> input; }
[require(miss)]
void change(inout rt::MissInput<Beyond> input) { input = {}; }

// The host fills the table of the shaders.
static rt::TraceProgramDescriptor<Shaders> own_table;
Optional<rt::TraceProgramDescriptor<Shaders>> maybe_table;

// The interface of a shader has no values.
rt::IMissShader any_shader;
