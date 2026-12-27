#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Surface_0
{
    float device* list_0;
    texture2d<float, access::sample> image_0;
    int count_0;
};

struct Group_0
{
    array<Surface_0, int(2)> surfaces_0;
    int padding_0;
};

struct Scene_0
{
    array<Group_0, int(3)> groups_0;
    float device* all_0;
};

struct _S2
{
    array<Scene_0, int(2)> inner_0;
};

struct images_block_0
{
    array<array<texture2d<float, access::sample>, int(5)>, int(2)> images_1;
};

struct _S3
{
    array<Surface_0, int(4)> inner_1;
};

struct _S4
{
    array<Surface_0, int(2)> inner_2;
};

struct Tool_0
{
    float scale_0;
    _S4 constant* surfaces_2;
    array<float constant*, int(3)> weights_0;
};

[[kernel]] void draw(uint3 id_0 [[thread_position_in_grid]], _S2 constant* scenes_0 [[buffer(0)]], images_block_0 constant* images_0 [[buffer(1)]], _S3 constant* surfaces_1 [[buffer(2)]], Tool_0 constant* tool_0 [[buffer(3)]], float device* result_0 [[buffer(4)]])
{
    result_0[int(0)] = scenes_0->inner_0[id_0.x].groups_0[id_0.y].surfaces_0[1U].list_0[id_0.z] + scenes_0->inner_0[1U].all_0[int(0)];
    result_0[int(1)] = float(int(uint(scenes_0->inner_0[0U].groups_0[2U].padding_0) + uint(scenes_0->inner_0[0U].groups_0[id_0.z].surfaces_0[0U].count_0)));
    result_0[int(2)] = scenes_0->inner_0[1U].groups_0[2U].surfaces_0[1U].image_0.read(uint2(int2(int(0))), uint(int(0))).x + images_0->images_1[id_0.x][3U].read(uint2(int2(int(0))), uint(int(0))).x;
    result_0[int(3)] = surfaces_1->inner_1[id_0.x].list_0[int(1)] + float(surfaces_1->inner_1[2U].count_0);
    result_0[int(4)] = tool_0->surfaces_2->inner_2[1U].list_0[int(1)] + float(tool_0->surfaces_2->inner_2[id_0.x].count_0) + tool_0->scale_0 * *tool_0->weights_0[id_0.y] + *tool_0->weights_0[2U];
}
