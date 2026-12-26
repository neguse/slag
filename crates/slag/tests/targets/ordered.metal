#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct pixelInput_0
{
    float4 color_0 [[user(COLOR)]];
};

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

[[fragment]] pixelOutput_0 blend(pixelInput_0 _S1 [[stage_in]], float4 at_0 [[position]], texture2d<float, access::read_write> layers_0 [[raster_order_group(0)]] [[texture(0)]], uint device* counts_0 [[raster_order_group(0)]] [[buffer(0)]], uint device* bytes_0 [[raster_order_group(0)]] [[buffer(1)]], texture_buffer<float, access::read_write> totals_0 [[raster_order_group(0)]] [[texture(1)]])
{
    uint2 p_0 = uint2(at_0.xy);
    float4 _S2;
    if(_S1.color_0.w == 0.0f)
    {
        _S2 = layers_0.read(p_0);
    }
    else
    {
        uint _S3 = p_0.x;
        counts_0[_S3] = counts_0[_S3] + 1U;
        *(uint device*)((uchar device*)bytes_0 + 4U * p_0.y) = counts_0[p_0.x];
        uint _S4 = p_0.x;
        totals_0.fence();
        totals_0.write(totals_0.read(_S4) + _S1.color_0, _S4);
        totals_0.fence();
        float4 all_0 = layers_0.read(p_0) * float4(1.0f - _S1.color_0.w) + _S1.color_0;
        layers_0.fence();
        layers_0.write(all_0, p_0);
        layers_0.fence();
        _S2 = all_0;
    }
    return pixelOutput_0{ _S2 };
}
