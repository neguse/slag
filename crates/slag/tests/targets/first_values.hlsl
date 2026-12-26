struct Light_0
{
    float3 color_0;
    float2x2 turn_0;
};

static Light_0 light_0 = { float3(6.0f, 4.0f, 4.0f), float2x2(float2(2.0f, 0.0f), (float2)2.0f) };

static const float3x3 corner_0 = float3x3(float3(1.0f, 2.0f, 3.0f), float3(5.0f, 6.0f, 7.0f), float3(9.0f, 10.0f, 11.0f));

static const float3 row_0 = float3(5.0f, 6.0f, 7.0f);

static const float table_0[6L] = { 0.0f, 1.0f, 4.0f, 9.0f, -1.0f, 25.0f };

static int length_0 = 5L;

RWStructuredBuffer<float> o_0 : register(u0);

[shader("compute")]
[numthreads(1, 1, 1)]
void fill(uint3 id_0 : SV_DispatchThreadID)
{
    uint i_0 = id_0.x;
    uint _S1 = i_0 % 3U;
    light_0.color_0[_S1] = light_0.color_0[_S1] + corner_0[_S1].z;
    uint _S2 = 4U * i_0;
    o_0[_S2] = light_0.color_0.y + light_0.turn_0[i_0 & 1U].x;
    o_0[_S2 + 1U] = row_0[_S1];
    o_0[_S2 + 2U] = table_0[i_0 % 6U];
    o_0[_S2 + 3U] = float(length_0);
}
