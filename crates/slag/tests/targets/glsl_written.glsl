#version 450

layout(std430, binding = 0) writeonly buffer block_SLANG_ParameterGroup_Result_0
{
    vec4 result_0[];
} Result_0;

struct SLANG_ParameterGroup_Sum_0
{
    uint sum_0;
};

layout(std430, binding = 1) buffer block_SLANG_ParameterGroup_Sum_0
{
    uint sum_0;
} Sum_0;

struct SLANG_ParameterGroup_Mixed_0
{
    int told_0;
    int both_0;
};

layout(std430, binding = 2) buffer block_SLANG_ParameterGroup_Mixed_0
{
    writeonly int told_0;
    int both_0;
} mixed_0;

int twice_0(int x_0)
{
    return int(2U * uint(x_0));
}

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    Result_0.result_0[gl_GlobalInvocationID.x] = vec4(1.0);
    Result_0.result_0[0].x = 2.0;
    atomicAdd(Sum_0.sum_0, 1U);
    mixed_0.told_0 = 1;
    mixed_0.told_0 = twice_0(mixed_0.both_0);
}
