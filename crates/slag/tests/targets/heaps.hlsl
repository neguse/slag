struct Object_0
{
    uint2 values_0;
    uint2 light_0;
    uint2 turns_0;
    uint texture_0;
};

StructuredBuffer<Object_0> objects_0 : register(t0);

RWStructuredBuffer<float4> colors_0 : register(u0);

struct Light_0
{
    float3 color_0;
    float power_0;
};

float4 pick_0(uint t_0, uint s_0)
{
    Texture2D<float4> _S1 = Texture2D<float4>(ResourceDescriptorHeap[t_0]);
    SamplerState _S2 = SamplerState(SamplerDescriptorHeap[s_0]);
    return _S1.SampleLevel(_S2, (float2)0.5f, 0.0f);
}

[shader("compute")]
[numthreads(4, 1, 1)]
void gather(uint3 id_0 : SV_DispatchThreadID, uint group_0 : SV_GroupIndex)
{
    uint _S3 = id_0.x;
    uint2 _S4 = objects_0[_S3].values_0;
    uint2 value_0 = objects_0[_S3].light_0;
    uint2 bindless_0 = objects_0[_S3].turns_0;
    uint index_0 = objects_0[_S3].texture_0;
    uint _S5 = NonUniformResourceIndex(_S4.x);
    RWStructuredBuffer<float> _S6 = RWStructuredBuffer<float>(ResourceDescriptorHeap[_S5]);
    ConstantBuffer<Light_0> _S7 = ConstantBuffer<Light_0>(ResourceDescriptorHeap[value_0.x]);
    _S6[group_0] = _S6[group_0] + _S7.power_0;
    RWStructuredBuffer<float2[2L]> _S8 = RWStructuredBuffer<float2[2L]>(ResourceDescriptorHeap[bindless_0.x]);
    RWStructuredBuffer<float> _S9 = RWStructuredBuffer<float>(ResourceDescriptorHeap[_S5]);
    float _S10 = _S9[int(0)];
    _S8[group_0][0U] = (float2)_S10;
    _S8[group_0][1U] = (float2)_S10;
    ConstantBuffer<Light_0> _S11 = ConstantBuffer<Light_0>(ResourceDescriptorHeap[value_0.x]);
    ByteAddressBuffer _S12 = ByteAddressBuffer(ResourceDescriptorHeap[NonUniformResourceIndex(id_0.y)]);
    colors_0[id_0.x] = pick_0(index_0, 0U) * float4(_S11.color_0, asfloat(_S12.Load(4U)));
    if(all(_S4 == 0U))
    {
        colors_0[id_0.x] = (float4)0.0f;
    }
}
