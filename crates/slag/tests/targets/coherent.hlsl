struct Counts_0
{
    uint done_0;
    uint waiting_0[4L];
};

globallycoherent RWStructuredBuffer<Counts_0> counts_0 : register(u0);

globallycoherent RWStructuredBuffer<float> values_0 : register(u1);

RWStructuredBuffer<float> others_0 : register(u2);

globallycoherent RWByteAddressBuffer raw_0 : register(u3);

globallycoherent RWTexture2D<float> images_depth_0 : register(u0, space1);

RWTexture2D<float> images_plain_0 : register(u1, space1);

StructuredBuffer<float> fixed_0 : register(t0);

void add_0(uint i_0, float x_0)
{
    values_0[i_0] = values_0[i_0] + x_0;
}

void add_1(uint i_1, float x_1)
{
    others_0[i_1] = others_0[i_1] + x_1;
}

[shader("compute")]
[numthreads(8, 1, 1)]
void sweep(uint3 id_0 : SV_DispatchThreadID)
{
    InterlockedAdd(counts_0[int(0)].done_0, 1U);
    counts_0[1L].waiting_0[id_0.y] = 2U;
    add_0(id_0.x, fixed_0[id_0.x]);
    add_1(id_0.x, 1.0f);
    raw_0.Store(4U * id_0.x, raw_0.Load(0U) + 1U);
    images_depth_0[id_0.xy] = images_depth_0[id_0.yx] + images_plain_0[id_0.xy];
    AllMemoryBarrier();
}
