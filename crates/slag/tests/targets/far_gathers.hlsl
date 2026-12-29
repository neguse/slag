Texture2D<float4> image_0 : register(t0);

Texture2DArray<float> layers_0 : register(t1);

Texture2D<float> depth_0 : register(t2);

SamplerState near_0 : register(s0);

SamplerComparisonState compares_0 : register(s1);

StructuredBuffer<int2> offsets_0 : register(t3);

RWStructuredBuffer<float4> result_0 : register(u0);

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id_0 : SV_DispatchThreadID)
{
    float2 at_0 = float2(id_0.xy) / 64.0f;
    result_0[int(0)] = image_0.GatherGreen(near_0, at_0, offsets_0[id_0.x]);
    result_0[1L] = layers_0.Gather(near_0, float3(at_0, 2.0f), offsets_0[id_0.y]);
    result_0[2L] = depth_0.GatherCmp(compares_0, at_0, 0.5f, offsets_0[id_0.z]);
    result_0[3L] = image_0.Gather(near_0, at_0, int2(12L, int(-20)));
    result_0[4L] = image_0.GatherRed(near_0, at_0, int2(int(0), 1L), int2(7L, int(-8)), int2(8L, int(0)), int2(int(-3), 2L));
    result_0[5L] = image_0.Gather(near_0, at_0, int2(id_0.xy & 7U));
    int k_0 = int(0);
    for(;;)
    {
        if(!(k_0 < 4L))
        {
            break;
        }
        result_0[6L] = result_0[6L] + image_0.Gather(near_0, at_0, int2(k_0, k_0 - 2L));
        k_0 = k_0 + 1L;
    }
}
