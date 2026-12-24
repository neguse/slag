#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Point_natural_0
{
    packed_float3 at_0;
    float weight_1;
    array<packed_float3, int(3)> turn_0;
};

struct Roots_0
{
    Point_natural_0 device* points_0;
    packed_float4 device* colors_0;
};

float weight_0(Point_natural_0 device* from_0)
{
    return from_0->weight_1;
}

[[kernel]] void compute_main(uint3 id_0 [[thread_position_in_grid]], Roots_0 constant* roots_0 [[buffer(0)]])
{
    Point_natural_0 device* _S2 = (roots_0->points_0 + id_0.x);
    float3 _S3 = float3(_S2->turn_0[0U]);
    float3 _S4 = float3(_S2->turn_0[1U]);
    float3 _S5 = float3(_S2->turn_0[2U]);
    float p_0 = _S2->weight_1 + weight_0(roots_0->points_0);
    Point_natural_0 device* _S6 = roots_0->points_0;
    _S6->at_0 = float3(_S2->at_0);
    _S6->weight_1 = p_0;
    _S6->turn_0[0U] = _S3;
    _S6->turn_0[1U] = _S4;
    _S6->turn_0[2U] = _S5;
    float4 color_0 = float4(*roots_0->colors_0);
    *(roots_0->colors_0 + int(1)) = color_0;
    *roots_0->colors_0 = color_0.wzyx;
}
