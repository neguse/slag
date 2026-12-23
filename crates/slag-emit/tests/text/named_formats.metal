#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

[[kernel]] void main_cs(uint3 dispatchThreadID_0 [[thread_position_in_grid]], texture2d<float, access::write> named_0 [[texture(0)]], array<texture2d<float, access::write>, int(2)> many_0 [[texture(1)]], texture2d<float, access::write> plain_0 [[texture(3)]], texture2d<float, access::write> positive_0 [[texture(4)]], texture2d<float, access::write> signed_0 [[texture(5)]])
{
    uint2 _S2 = dispatchThreadID_0.xy;
    named_0.write(float4(0.0f), _S2);
    many_0[int(1)].write(float4(0.0f), _S2);
    plain_0.write(float4(0.0f), _S2);
    positive_0.write(float4(0.0f), _S2);
    signed_0.write(float4(0.0f), _S2);
}
