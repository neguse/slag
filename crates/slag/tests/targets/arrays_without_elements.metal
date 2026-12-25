#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Material_0
{
    float4 color_0;
};

[[kernel]] void run(uint3 id_0 [[thread_position_in_grid]], texture2d<float, access::sample> first_0 [[texture(0)]], texture2d<float, access::sample> second_0 [[texture(1)]], Material_0 constant* material_0 [[buffer(0)]], array<texture2d<float, access::sample>, int(1)> material_base_0 [[texture(2)]], packed_float4 device* result_0 [[buffer(1)]])
{
    float4 sum_0 = first_0.read(uint2(int2(int(0))), uint(int(0))) + second_0.read(uint2(int2(int(0))), uint(int(0)));
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < int(0)))
        {
            break;
        }
        sum_0 = sum_0 + (float4(0.0f) + float4(0.0f)) + (float4(0.0f) + float4(0.0f));
        i_0 = i_0 + int(1);
    }
    result_0[int(0)] = sum_0 + material_0->color_0 + material_base_0[0U].read(uint2(int2(int(0))), uint(int(0)));
}
