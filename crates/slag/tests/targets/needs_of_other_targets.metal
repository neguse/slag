#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Pair_0
{
    float a_0;
    float b_0;
};

float sum_of_0(Pair_0 p_0)
{
    return p_0.a_0 + p_0.b_0;
}

[[kernel]] void main_0(uint3 at_0 [[thread_position_in_grid]], float device* sums_0 [[buffer(0)]])
{
    uint _S2 = at_0.x;
    float _S3 = sum_of_0(Pair_0{ float(at_0.x), 0.5f });
    sums_0[_S2] = _S3;
}
