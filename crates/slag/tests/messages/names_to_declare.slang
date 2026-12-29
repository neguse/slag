// What a call takes says how to declare a name that is only used.
Texture2D<float4> diffuse;
Texture2D<float> depth;
RWStructuredBuffer<float4> result;

struct Light { float3 color; float strength; };
float shade(Light light, uint count) { return light.strength * count; }
float pick(int which) { return which; }
float pick(float2 at) { return at.x; }

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    result[0] = diffuse.SampleLevel(diffuse_smp, uv, 0);
    result[1] = depth.SampleCmpLevelZero(shadow_smp, 0.5, 0.5);
    result[2] = shade(sun, id.x) + dot(normal, float3(0, 1, 0));
    uint width;
    // The variable beside it says which of the functions is meant.
    diffuse.GetDimensions(width, height);
    // Each of these functions takes something else, and nothing says which one is meant.
    result[3] = pick(where) + saturate(level);
    RayQuery<RAY_FLAG_NONE> q;
    q.TraceRayInline(scene, 0, 0xff, ray);
}
