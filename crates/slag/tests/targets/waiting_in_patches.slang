// targets: spirv glsl
// The points of a patch can wait for each other on Vulkan, and GLSL allows that only in the entry point itself.

struct Factors
{
    float edges[3] : SV_TessFactor;
    float inside : SV_InsideTessFactor;
};

struct Corner
{
    float4 place : SV_Position;
};

RWStructuredBuffer<float4> places;

Factors fold()
{
    return { { 1, 1, 1 }, 1 };
}

void wait()
{
    DeviceMemoryBarrierWithGroupSync();
}

[shader("hull")]
[domain("tri")]
[partitioning("integer")]
[outputtopology("triangle_cw")]
[outputcontrolpoints(3)]
[patchconstantfunc("fold")]
Corner hull(InputPatch<Corner, 3> from, uint i : SV_OutputControlPointID)
{
    places[i] = from[i].place;
    wait();
    return { places[(i + 1) % 3] };
}
