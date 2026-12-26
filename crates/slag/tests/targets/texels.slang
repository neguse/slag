// targets: spirv metal-3.1 glsl hlsl dxil
// Shaders that count in textures and look at the counts, in the same thread and behind a barrier.
// One of them only looks, so its reads stay the fast ones.

struct Images
{
    RWTexture2D<uint> count;
    RWTexture2DArray<int> layers[2];
}

ParameterBlock<Images> images;
RWTexture3D<uint> room;
RWBuffer<uint> list;
RWTexture2D<float> shade;
RWStructuredBuffer<uint> o;

uint add(RWTexture2D<uint> to, uint2 at, uint n)
{
    InterlockedAdd(to[at], n);
    return to[at];
}

[shader("compute")]
[numthreads(8, 8, 1)]
void count(uint3 id : SV_DispatchThreadID)
{
    images.count[id.xy] = 1;
    uint sum = add(images.count, id.xy, id.x);
    AllMemoryBarrierWithGroupSync();
    sum += images.count[id.yx];
    InterlockedMax(images.layers[id.x & 1][id], 7);
    images.layers[1][id] += 2;
    InterlockedOr(room[id], 4);
    room[id] ^= 1;
    uint old;
    InterlockedCompareExchange(list[id.x], 3, 4, old);
    list[id.x] = old + list[id.y];
    // No atomic instruction changes this one.
    float before = shade[id.xy];
    shade[id.xy] = sum;
    o[id.x] = asuint(before + shade[id.xy]);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void show(uint3 id : SV_DispatchThreadID)
{
    o[id.x] = images.count[id.xy] + list[id.x];
}
