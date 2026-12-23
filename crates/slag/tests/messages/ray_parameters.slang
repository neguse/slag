// Which values the stages of ray tracing receive.

struct Payload { float4 color; };
struct Sphere { float3 normal; };
struct Box { float2 at; };

RaytracingAccelerationStructure scene;

[shader("raygeneration")] void starts(float2 at) {}
[shader("raygeneration")] void gives(out Payload p) { p.color = 1; }
[shader("intersection")] void finds(inout Payload p) { p.color = 1; }
[shader("miss")] void misses(inout Payload p, float2 at) { p.color = at.xyxy; }
[shader("callable")] void serves(inout Payload p, Sphere s) { p.color.xyz = s.normal; }
