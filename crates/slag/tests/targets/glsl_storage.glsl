#version 450

uvec3 x_gl_GlobalInvocationID_0;

layout(std430, binding = 0) buffer block_SLANG_ParameterGroup_Numbers_0
{
    float numbers_0[];
} Numbers_0;

struct Item_0
{
    vec4 color_0;
    int next_0;
};

layout(std430, binding = 1) readonly buffer block_SLANG_ParameterGroup_Items_0
{
    Item_0 list_0[];
} items_0;

layout(std430, binding = 3) buffer block_SLANG_ParameterGroup_Others_0
{
    float others_0[];
} Others_0;

struct SLANG_ParameterGroup_Totals_0
{
    vec4 sum_0;
    int counts_0[4];
};

layout(std430, binding = 2) buffer block_SLANG_ParameterGroup_Totals_0
{
    vec4 sum_0;
    int counts_0[4];
} totals_0;

layout(local_size_x = 8, local_size_y = 1, local_size_z = 1) in;
void main()
{
    x_gl_GlobalInvocationID_0 = gl_GlobalInvocationID;
    uint i_0 = x_gl_GlobalInvocationID_0.x;
    Numbers_0.numbers_0[i_0] = items_0.list_0[i_0].color_0.x * float(items_0.list_0[i_0 + 1U].next_0);
    totals_0.sum_0 = items_0.list_0[i_0].color_0;
    uint _S1 = i_0 % 4U;
    totals_0.counts_0[_S1] = totals_0.counts_0[_S1] + 1;
    totals_0.sum_0.w = Numbers_0.numbers_0[i_0 + 1U];
    Others_0.others_0[i_0] = Numbers_0.numbers_0[i_0 + 2U];
}
