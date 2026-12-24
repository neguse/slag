// targets: spirv glsl
// Slang's attributes for the variables that shaders of rays exchange. The compiler finds a number where the source gives none.

struct Payload { float4 color; }
struct Nothing {}
struct Corner { float2 at; }

[__vulkanRayPayload(1)] static Payload first;
[__vulkanRayPayload] static Payload second;
[__vulkanCallablePayload(3)] static Payload called;
[__vulkanCallablePayload] static Nothing nothing;
[__vulkanHitObjectAttributes(2)] static Corner corner;

RaytracingAccelerationStructure scene;
RWStructuredBuffer<float4> seen;

[shader("raygeneration")]
void shoot()
{
    RayDesc ray = { float3(0), 0, float3(0, 0, 1), 100 };
    TraceRay(scene, 0, 0xff, 0, 1, 0, ray, first);
    TraceRay(scene, 0, 0xff, 0, 1, 1, ray, second);
    CallShader(0, called);
    CallShader(1, nothing);
    corner.at = first.color.xy;
    seen[0] = first.color + second.color + called.color + corner.at.xyxy;
}
