struct Object_0
{
    uint2 values_0;
    uint2 light_0;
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

bool all_0(bool2 x_0)
{
    return all(x_0);
}

[shader("compute")]
[numthreads(4, 1, 1)]
void gather(uint3 id_0 : SV_DispatchThreadID, uint group_0 : SV_GroupIndex)
{
    uint _S3 = id_0.x;
    uint2 _S4 = objects_0[_S3].values_0;
    uint2 value_0 = objects_0[_S3].light_0;
    uint index_0 = objects_0[_S3].texture_0;
    RWStructuredBuffer<float> _S5 = RWStructuredBuffer<float>(ResourceDescriptorHeap[NonUniformResourceIndex(_S4.x)]);
    ConstantBuffer<Light_0> _S6 = ConstantBuffer<Light_0>(ResourceDescriptorHeap[value_0.x]);
    _S5[group_0] = _S5[group_0] + _S6.power_0;
    ConstantBuffer<Light_0> _S7 = ConstantBuffer<Light_0>(ResourceDescriptorHeap[value_0.x]);
    ByteAddressBuffer _S8 = ByteAddressBuffer(ResourceDescriptorHeap[NonUniformResourceIndex(id_0.y)]);
    colors_0[id_0.x] = pick_0(index_0, 0U) * float4(_S7.color_0, asfloat(_S8.Load(4U)));
    if(all_0(_S4 == 0U))
    {
        colors_0[id_0.x] = (float4)0.0f;
    }
}
