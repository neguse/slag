#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct list_block_0
{
    int device* list_1;
};

struct picture_block_0
{
    texture2d<float, access::sample> picture_1;
};

struct scale_block_0
{
    int constant* scale_1;
};

struct Tints_0
{
    float constant* main_0;
    array<float2, int(2)> constant* turn_0;
    float bias_0;
};

[[kernel]] void computeMain(uint3 id_0 [[thread_position_in_grid]], list_block_0 constant* list_0 [[buffer(0)]], picture_block_0 constant* picture_0 [[buffer(1)]], scale_block_0 constant* scale_0 [[buffer(2)]], Tints_0 constant* tints_0 [[buffer(3)]])
{
    list_0->list_1[id_0.x] = int(uint(int(picture_0->picture_1.read(id_0.xy, uint(int(0))).x + (*tints_0->main_0 + (*tints_0->turn_0)[int(1)].x + tints_0->bias_0))) * uint(*scale_0->scale_1));
}
