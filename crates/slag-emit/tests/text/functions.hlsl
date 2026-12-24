RWStructuredBuffer<float4> out_0 : register(u0);

StructuredBuffer<float4> src_0 : register(t0);

struct Ray_0
{
    float3 origin_0;
    float3 direction_0;
};

float4 read_0(uint at_0)
{
    return src_0[at_0];
}

[noinline]
float half_0(float float_0)
{
    return float_0 * 0.5f;
}

float advance_0(inout Ray_0 ray_0, float t_0, out bool hit_0)
{
    float3 _S1 = ray_0.origin_0 + ray_0.direction_0 * t_0;
    ray_0.origin_0 = _S1;
    float _S2 = length(_S1);
    hit_0 = _S2 > 1.0f;
    return half_0(_S2);
}

float sum_0(float values_0[3L])
{
    return values_0[int(0)] + values_0[1L] + values_0[2L];
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint groupIndex_0 : SV_GroupIndex)
{
    float4 _S3 = read_0(groupIndex_0);
    Ray_0 ray_1 = { _S3.xyz, float3(0.0f, 0.0f, 1.0f) };
    bool vec_0;
    float _S4 = _S3.w;
    float _S5 = advance_0(ray_1, _S4, vec_0);
    float _S6[3L] = { vec_0 ? _S5 : -1.0f, _S4, _S5 };
    out_0[groupIndex_0] = float4(ray_1.origin_0, sum_0(_S6));
}
