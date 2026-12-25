struct Object_0
{
    uint2 picture_0;
    uint2 plain_0;
};

StructuredBuffer<Object_0> objects_0 : register(t0);

RWStructuredBuffer<float4> colors_0 : register(u0);

float4 pick_0(uint picture_1, uint picture_2, uint picture_3)
{
    Texture2D<float4> _S1 = Texture2D<float4>(ResourceDescriptorHeap[picture_1]);
    SamplerState _S2 = SamplerState(SamplerDescriptorHeap[picture_2]);
    return _S1.SampleLevel(_S2, (float2)0.5f, 0.0f);
}

[shader("compute")]
[numthreads(4, 1, 1)]
void gather(uint3 id_0 : SV_DispatchThreadID)
{
    uint _S3 = id_0.x;
    uint2 bindless_0 = objects_0[_S3].picture_0;
    uint _S4 = bindless_0.y;
    Texture2D<float4> _S5 = Texture2D<float4>(ResourceDescriptorHeap[objects_0[_S3].plain_0.x]);
    colors_0[id_0.x] = pick_0(bindless_0.x, _S4, _S4) + _S5.Load(int3((int2)int(0), int(0)));
}
