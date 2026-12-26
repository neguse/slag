#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct GlobalParams_0
{
    array<float, int(4)> weights_0;
};

[[kernel]] void compute(uint3 id_0 [[thread_position_in_grid]], float device* result_0 [[buffer(1)]], GlobalParams_0 constant* globalParams_0 [[buffer(0)]])
{
    result_0[int(0)] = globalParams_0->weights_0[id_0.x] + globalParams_0->weights_0[2U];
}
