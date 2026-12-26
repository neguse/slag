#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Box_0
{
    float after_0;
};

struct Box_1
{
    float after_1;
};

struct SLANG_ParameterGroup_Given_0
{
    Box_1 given_0;
    float factor_0;
};

struct Box_2
{
    float after_2;
};

void take_0(float thread* y_0)
{
    *y_0 = *y_0 + 1.0f;
}

void change_0(float y_1, float device* result_0)
{
    result_0[int(1)] = y_1;
}

[[kernel]] void compute(uint3 id_0 [[thread_position_in_grid]], SLANG_ParameterGroup_Given_0 constant* Given_0 [[buffer(0)]], float device* result_0 [[buffer(1)]], Box_2 device* boxes_0 [[buffer(2)]])
{
    threadgroup array<Box_0, int(3)> shared_0;
    float sum_0 = Given_0->given_0.after_1 * Given_0->factor_0;
    take_0(&sum_0);
    change_0(sum_0, result_0);
    shared_0[id_0.x % 3U].after_0 = 2.0f;
    boxes_0[id_0.x].after_2 = shared_0[int(0)].after_0;
    result_0[int(0)] = boxes_0[int(1)].after_2 + 0.0f;
}
