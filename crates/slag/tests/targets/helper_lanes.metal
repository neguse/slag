#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct pixelInput_0
{
    float cut_0 [[user(CUT)]];
};

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

[[fragment]] pixelOutput_0 shade(pixelInput_0 _S1 [[stage_in]], float4 at_0 [[position]], uint device* seen_0 [[buffer(0)]])
{
    if(_S1.cut_0 < 0.5f)
    {
        discard_fragment();
    }
    float slope_0 = dfdx(_S1.cut_0);
    float4 _S2;
    if(simd_is_helper_thread())
    {
        _S2 = float4(0.0f);
    }
    else
    {
        seen_0[uint(at_0.x)] = 1U;
        _S2 = float4(slope_0);
    }
    return pixelOutput_0{ _S2 };
}
