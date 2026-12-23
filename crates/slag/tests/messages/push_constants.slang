struct View
{
    float4 color;
}

struct Fog
{
    float start;
}

[[vk::push_constant]] ConstantBuffer<View> view;
[[vk::push_constant]] Fog fog;

RWStructuredBuffer<float4> result;

float fogged(float depth)
{
    return depth - fog.start;
}

// Each entry point has its own limit, and what it does not use does not count.
[shader("compute")]
[numthreads(1, 1, 1)]
void colors()
{
    result[0] = view.color;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void depths(uint3 id : SV_DispatchThreadID)
{
    result[id.x] = fogged(id.y);
}

[shader("compute")]
[numthreads(1, 1, 1)]
void both(uint3 id : SV_DispatchThreadID)
{
    result[id.x] = view.color * fogged(id.y);
}

// The parameters of an entry point that the host sets are push constants too.
[shader("compute")]
[numthreads(1, 1, 1)]
void with_parameters(uint3 id : SV_DispatchThreadID, uniform float scale, uniform float3 offset)
{
    result[id.x] = view.color * scale + offset.xyzz;
}
