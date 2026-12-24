#version 450

layout(r32ui)
layout(binding = 0)
uniform coherent volatile writeonly uimage2D shown_0;

layout(r32ui)
layout(binding = 1)
uniform restrict readonly uimage2D source_0;

struct SLANG_ParameterGroup_Flags_0
{
    uint ready_0;
};

coherent layout(std430, binding = 2) volatile buffer block_SLANG_ParameterGroup_Flags_0
{
    uint ready_0;
} flags_0;

coherent layout(std430, binding = 3) buffer block_SLANG_ParameterGroup_Shared_0
{
    coherent uint count_0;
    restrict uint total_0;
    volatile writeonly uint last_0;
    readonly uint items_0[];
} parts_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint read_0 = imageLoad(source_0, ivec2(0)).x + flags_0.ready_0;
    imageStore(shown_0, ivec2(0), uvec4(read_0));
    parts_0.count_0 = parts_0.count_0 + read_0;
    parts_0.total_0 = parts_0.total_0 + parts_0.items_0[1];
    parts_0.last_0 = read_0;
}
