struct Light_0
{
    float3 color_0;
    float falloff_0[2L];
};

struct Push_0
{
    float4 view_0[4L];
    float4 rows_0[3L];
    float3 columns_0[4L];
    float2 turn_0[2L];
    int2 steps_0[2L];
    float weights_0[3L];
    float4 planes_0[4L];
    Light_0 lights_0[2L];
};

cbuffer push_0 : register(b0)
{
    Push_0 push_0;
}

RWStructuredBuffer<float4> result_0 : register(u0);

[shader("compute")]
[numthreads(1, 1, 1)]
void run(uint3 id_0 : SV_DispatchThreadID)
{
    result_0[int(0)] = mul(float4x4(push_0.view_0[0U], push_0.view_0[1U], push_0.view_0[2U], push_0.view_0[3U]), float4(1.0f, 2.0f, 3.0f, 4.0f)) + push_0.view_0[id_0.x];
    result_0[1L] = float4(mul(float3x4(push_0.rows_0[0U], push_0.rows_0[1U], push_0.rows_0[2U]), float4(1.0f, 2.0f, 3.0f, 4.0f)), push_0.rows_0[1L][id_0.y]);
    result_0[2L] = float4(mul(transpose(float4x3(push_0.columns_0[0U], push_0.columns_0[1U], push_0.columns_0[2U], push_0.columns_0[3U])), float4(1.0f, 2.0f, 3.0f, 4.0f)), push_0.columns_0[id_0.y].y);
    result_0[3L] = float4(mul(float2x2(push_0.turn_0[0U], push_0.turn_0[1U]), float2(1.0f, 2.0f)), float2(push_0.steps_0[1L]));
    result_0[4L] = push_0.weights_0[1L] + push_0.weights_0[id_0.x] + push_0.planes_0[id_0.y];
    result_0[5L] = float4(push_0.lights_0[1L].color_0, push_0.lights_0[id_0.x].falloff_0[id_0.y]);
}
