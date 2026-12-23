static uint3 x_gl_GlobalInvocationID_0;

RWStructuredBuffer<float> Numbers_0 : register(u0);

struct Item_0
{
    float4 color_0;
    int next_0;
};

RWStructuredBuffer<Item_0> items_0 : register(u1);

RWStructuredBuffer<float> Others_0 : register(u2);

struct SLANG_ParameterGroup_Totals_0
{
    float4 sum_0;
    int counts_0[4L];
};

RWStructuredBuffer<SLANG_ParameterGroup_Totals_0> totals_0 : register(u3);

[shader("compute")]
[numthreads(8, 1, 1)]
void main(uint3 x_gl_GlobalInvocationID_1 : SV_DispatchThreadID)
{
    x_gl_GlobalInvocationID_0 = x_gl_GlobalInvocationID_1;
    uint i_0 = x_gl_GlobalInvocationID_0.x;
    Numbers_0[i_0] = items_0[i_0].color_0.x * float(items_0[i_0 + 1U].next_0);
    totals_0[0U].sum_0 = items_0[i_0].color_0;
    uint _S1 = i_0 % 4U;
    totals_0[0U].counts_0[_S1] = totals_0[0U].counts_0[_S1] + 1L;
    totals_0[0U].sum_0.w = Numbers_0[i_0 + 1U];
    Others_0[i_0] = Numbers_0[i_0 + 2U];
}
