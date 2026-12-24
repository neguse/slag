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

[[kernel]] void computeMain(uint3 id_0 [[thread_position_in_grid]], list_block_0 constant* list_0 [[buffer(0)]], picture_block_0 constant* picture_0 [[buffer(1)]])
{
    list_0->list_1[id_0.x] = int(picture_0->picture_1.read(id_0.xy, uint(int(0))).x);
}
