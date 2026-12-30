// targets: hlsl-6.8
// A compiler of HLSL refuses these for Direct3D, but may accept them for other devices.

struct Large
{
    float4 many[129];
}

StructuredBuffer<Large> larges;
RasterizerOrderedByteAddressBuffer pixels;
RWStructuredBuffer<float> results;
Texture2D image;
SamplerState smooth;
groupshared float4 shared[2049];

[shader("compute")]
[numthreads(64, 17, 1)]
void crowd(uint i : SV_GroupIndex)
{
    results[i] = i;
}

[shader("compute")]
[numthreads(100, 2147483647, 2147483647)]
void masses(uint i : SV_GroupIndex)
{
    results[i] = i;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void element(uint i : SV_GroupIndex)
{
    results[i] = larges[i].many[i].x;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void order(uint i : SV_GroupIndex)
{
    pixels.Store(0, i);
}

[shader("compute")]
[numthreads(4, 1, 1)]
void share(uint i : SV_GroupIndex)
{
    shared[i] = i;
    GroupMemoryBarrierWithGroupSync();
    results[i] = shared[i ^ 1].x;
}

[shader("compute")]
[numthreads(6, 1, 1)]
void slopes(uint i : SV_GroupIndex)
{
    results[i] = image.Sample(smooth, float2(i)).x;
}

[shader("compute")]
[numthreads(4, 1, 2)]
void deep(uint i : SV_GroupIndex)
{
    results[i] = image.Sample(smooth, float2(i)).x;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void forever(uint i : SV_GroupIndex)
{
    while (true)
        results[i] += 1;
}

[shader("fragment")]
float side(float4 place : SV_Position) : SV_DepthLessEqual
{
    return place.z * 0.5;
}

[shader("amplification")]
[numthreads(1, 1, 1)]
void nothing()
{
}

struct Payload
{
    uint first;
}

groupshared Payload payload;

[shader("amplification")]
[numthreads(1, 1, 1)]
void twice(uint i : SV_GroupIndex)
{
    payload.first = i;
    if (i == 0)
        DispatchMesh(1, 1, 1, payload);
    else
        DispatchMesh(2, 1, 1, payload);
}
