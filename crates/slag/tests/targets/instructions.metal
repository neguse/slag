#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct pixelInput_0
{
    float2 uv_0 [[user(TEXCOORD)]];
};

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

float split_0(float a_0, float thread* whole_0)
{
    *whole_0 = trunc(a_0);
    return a_0 - *whole_0;
}

bool in_all_0(bool a_1)
{
    return simd_all(a_1);
}

float2 to_degrees_0(float2 a_2)
{
    return a_2 * 57.295780181884766f;
}

float part_0(float2 a_3, int at_0)
{
    return a_3.y;
}

float down_0(float a_4)
{
    return floor(a_4);
}

void drop_0()
{
    discard_fragment();
}

[[fragment]] pixelOutput_0 pixel(pixelInput_0 _S1 [[stage_in]], uint device* counts_0 [[buffer(0)]])
{
    float whole_1;
    float rest_0 = split_0(_S1.uv_0.x, &whole_1);
    if(in_all_0(rest_0 > 0.5f))
    {
        drop_0();
    }
    uint before_0 = atomic_fetch_add_explicit((atomic_uint device*)&counts_0[int(1)], 2U, memory_order_relaxed);
    return pixelOutput_0{ float4(to_degrees_0(_S1.uv_0), rest_0 + whole_1 + part_0(_S1.uv_0, int(1)), down_0(_S1.uv_0.y) + float(before_0)) };
}
