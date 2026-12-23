RWStructuredBuffer<float4> colors_0 : register(u0);

struct Material_0
{
    uint2 base_0;
    uint2 sampler_0;
    float scale_0;
};

struct GlobalParams_0
{
    Material_0 material_0;
    uint2 details_0[2L];
};

cbuffer globalParams_0 : register(b0)
{
    GlobalParams_0 globalParams_0;
}

float4 read_0(uint t_0, float2 at_0)
{
    Texture2D<float4> _S1 = Texture2D<float4>(ResourceDescriptorHeap[t_0]);
    SamplerState _S2 = SamplerState(SamplerDescriptorHeap[globalParams_0.material_0.sampler_0.x]);
    return _S1.SampleLevel(_S2, at_0, 0.0f);
}

float4 Load_0(uint this_0, int3 location_0)
{
    Texture2D<float4> _S3 = Texture2D<float4>(ResourceDescriptorHeap[this_0]);
    return _S3.Load(location_0.xyz);
}

[shader("compute")]
[numthreads(4, 1, 1)]
void shade(uint3 id_0 : SV_DispatchThreadID)
{
    float2 at_1 = float2(id_0.xy) * globalParams_0.material_0.scale_0;
    colors_0[id_0.x] = read_0(globalParams_0.material_0.base_0.x, at_1) + read_0(globalParams_0.details_0[id_0.x % 2U].x, at_1) + Load_0(globalParams_0.material_0.base_0.x, int3(int2(id_0.xy), int(0)));
}
