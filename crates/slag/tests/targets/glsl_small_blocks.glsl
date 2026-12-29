#version 450

struct Count_0
{
    uint n_0;
};

layout(std140, binding = 0) buffer block_SLANG_ParameterGroup_Counts_0
{
    Count_0 counts_0[];
} Counts_0;

struct SLANG_ParameterGroup_Alone_0
{
    uint total_0;
};

layout(std140, binding = 1) buffer block_SLANG_ParameterGroup_Alone_0
{
    uint total_0;
} Alone_0;

struct Pair_0
{
    float a_0;
    float b_0;
};

struct SLANG_ParameterGroup_Pairs_0
{
    Pair_0 pair_0;
    Pair_0 pairs_0[2];
    float after_0;
};

layout(std140, binding = 2) buffer block_SLANG_ParameterGroup_Pairs_0
{
    Pair_0 pair_0;
    Pair_0 pairs_0[2];
    float after_0;
} Pairs_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    Alone_0.total_0 = Counts_0.counts_0[gl_GlobalInvocationID.x].n_0;
    Pairs_0.pairs_0[1].b_0 = Pairs_0.pair_0.a_0 + Pairs_0.after_0;
}
