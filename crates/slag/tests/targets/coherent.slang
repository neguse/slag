// targets: spirv metal glsl hlsl dxil
// Memory that threads of other groups see while the shader still runs.

struct Counts
{
    globallycoherent uint done;
    uint waiting[4];
}
struct Images
{
    globallycoherent RWTexture2D<float> depth;
    RWTexture2D<float> plain;
}

RWStructuredBuffer<Counts> counts;
globallycoherent RWStructuredBuffer<float> values;
RWStructuredBuffer<float> others;
globallycoherent RWByteAddressBuffer raw;
ParameterBlock<Images> images;
// Others can write to the same memory through another buffer, which only GLSL and SPIR-V can say of one that is only read.
globallycoherent StructuredBuffer<float> fixed;

void add(RWStructuredBuffer<float> to, uint i, float x) { to[i] += x; }

[shader("compute")]
[numthreads(8, 1, 1)]
void sweep(uint3 id : SV_DispatchThreadID)
{
    InterlockedAdd(counts[0].done, 1);
    counts[1].waiting[id.y] = 2;
    add(values, id.x, fixed[id.x]);
    add(others, id.x, 1);
    raw.Store(4 * id.x, raw.Load(0) + 1);
    images.depth[id.xy] = images.depth[id.yx] + images.plain[id.xy];
    AllMemoryBarrier();
}
