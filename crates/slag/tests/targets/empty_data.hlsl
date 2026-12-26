struct Row_0
{
    float4 head_0;
    float last_0;
};

struct SLANG_ParameterGroup_Given_0
{
    float factor_0;
    Row_0 row_0;
};

cbuffer Given_0 : register(b0)
{
    SLANG_ParameterGroup_Given_0 Given_0;
}

struct Row_1
{
    float4 head_1;
    float last_1;
};

RWStructuredBuffer<Row_1> rows_0 : register(u0);

RWStructuredBuffer<float> result_0 : register(u1);

[shader("compute")]
[numthreads(1, 1, 1)]
void compute(uint3 id_0 : SV_DispatchThreadID)
{
    float sum_0 = Given_0.factor_0 + Given_0.row_0.last_0 + (0.0f + 0.0f);
    rows_0[id_0.x].last_1 = 0.0f + 0.0f;
    result_0[int(0)] = sum_0 + rows_0[id_0.y].last_1;
}
