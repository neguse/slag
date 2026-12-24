Texture2D<float4> textures_texture_0[4L] : register(t0);

SamplerState textures_sampler_0[4L] : register(s0);

Texture2D<float> depths_0[2L] : register(t4);

RWStructuredBuffer<float4> result_0 : register(u0);

float4 Set_at_0(uint i_0, float2 uv_0)
{
    uint _S1 = NonUniformResourceIndex(i_0);
    return textures_texture_0[_S1].SampleLevel(textures_sampler_0[_S1], uv_0, 0.0f);
}

float4 blend_0(uint i_1)
{
    return Set_at_0(i_1, (float2)0.5f) + Set_at_0(i_1 + 1U, (float2)0.25f);
}

float4 both_0(uint i_2)
{
    return blend_0(i_2);
}

[shader("compute")]
[numthreads(1, 1, 1)]
void run(uint3 id_0 : SV_DispatchThreadID)
{
    int3 _S2 = int3(id_0);
    result_0[int(0)] = both_0(id_0.x) * depths_0[id_0.y].Load(_S2.xyz);
}
