// targets: spirv glsl hlsl dxil
// What rays carry besides plain structs. Vulkan has a variable for each type, and Direct3D wants structs with something in them.

struct Nothing {}
struct Part { Nothing nothing; bool hit; float2x3 turn; }
[raypayload] struct Said { float seen : read(caller) : write(closesthit, miss); float left : read(anyhit); }

RaytracingAccelerationStructure scene;
RWStructuredBuffer<float4> results;

void trace<T>(inout T payload, uint miss)
{
    RayDesc ray = { float3(0), 0, float3(1), 1 };
    TraceRay(scene, RAY_FLAG_NONE, 0xff, 0, 1, miss, ray, payload);
}

[shader("raygeneration")]
void every()
{
    float4 color = 1;
    trace(color, 0);
    float list[3] = { 1, 2, 3 };
    trace(list, 1);
    Nothing nothing;
    trace(nothing, 2);
    Part parts[2] = {};
    trace(parts[1], 3);
    Said said = {};
    trace(said, 4);
    CallShader(0, color.y);
    CallShader(1, nothing);
    results[0] = color * list[2] + parts[1].turn[1].xyzz * said.seen;
}

[shader("miss")] void number(inout float4 color) { color.w = 2; }
[shader("miss")] void numbers(inout float list[3]) { list[1] += list[0]; }
[shader("miss")] void none(inout Nothing nothing) { results[1] = 3; }
[shader("miss")] void without() { results[1] = 4; }
[shader("closesthit")] void part(inout Part p) { p.hit = !p.hit; p.turn[1] = WorldRayOrigin(); }
[shader("closesthit")] void place(float2 at) { results[1] = at.xyxy; }
// A payload in two parameters is one struct, and a parameter without content needs no place.
[shader("anyhit")] void both(float at[2], inout Nothing nothing, inout Said said, out uint count) { count = 3; said.seen = said.left * at[1]; }
[shader("callable")] void change(inout float x) { x *= 2; }
[shader("intersection")] void empty() { ReportHit(1, 0, Nothing()); ReportHit(2, 0, Nothing()); }
