Texture2D<unorm float4> colour_0 : register(t0);

Texture2D<snorm float2> slope_0[2L] : register(t1);

SamplerState smooth_0 : register(s0);

RWTexture2D<unorm float4> result_0 : register(u0);

RWStructuredBuffer<uint> codes_0 : register(u1);

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint3 id_0 : SV_DispatchThreadID)
{
    int3 _S1 = int3(id_0);
    uint code_0;
    float4 c_0 = colour_0.Load(_S1.xyz, int2(1L, int(0)), code_0);
    float2 _S2 = float2(id_0.xy) / 256.0f;
    half2 s_0 = half2(slope_0[id_0.x & 1U].SampleLevel(smooth_0, _S2, 0.0f));
    result_0[id_0.xy] = float4(half4(c_0) * s_0.x + half4(colour_0.Gather(smooth_0, _S2)) * s_0.y + half4(result_0[id_0.xy]));
    codes_0[id_0.x] = code_0;
}
