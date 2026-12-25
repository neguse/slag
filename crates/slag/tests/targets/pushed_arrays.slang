// Push constants with matrices and arrays. WGSL allows no arrays there, so every element is a member.

struct Light
{
    float3 color;
    float falloff[2];
};

struct Push
{
    float4x4 view;
    row_major float3x4 rows;
    column_major float3x4 columns;
    float2x2 turn;
    int2x2 steps;
    float weights[3];
    float4 planes[4];
    Light lights[2];
};

[[vk::push_constant]] ConstantBuffer<Push> push;
RWStructuredBuffer<float4> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void run(uint3 id : SV_DispatchThreadID)
{
    result[0] = mul(push.view, float4(1, 2, 3, 4)) + push.view[id.x];
    result[1] = float4(mul(push.rows, float4(1, 2, 3, 4)), push.rows[1][id.y]);
    result[2] = float4(mul(push.columns, float4(1, 2, 3, 4)), push.columns[1][id.y]);
    result[3] = float4(mul(push.turn, float2(1, 2)), push.steps[1]);
    result[4] = push.weights[1] + push.weights[id.x] + push.planes[id.y];
    result[5] = float4(push.lights[1].color, push.lights[id.x].falloff[id.y]);
}
