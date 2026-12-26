#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

[[kernel]] void main_cs(uint3 dispatchThreadID_0 [[thread_position_in_grid]], texture2d<float, access::read_write> both_0 [[texture(0)]], texture2d<float, access::write> written_0 [[texture(1)]], texture2d<uint, access::read_write> counts_0 [[texture(2)]], texture2d_array<int, access::read_write> layers_0 [[texture(3)]])
{
    uint2 _S2 = dispatchThreadID_0.xy;
    float _S3 = both_0.read(_S2).x;
    both_0.fence();
    both_0.write(float4(1.0f, 0.0f, 0.0f, 0.0f), _S2);
    both_0.fence();
    written_0.write(float4(_S3 + both_0.read(_S2).x, 0.0f, 0.0f, 0.0f), _S2);
    counts_0.atomic_store(uint4(3U), _S2);
    uint _S4 = counts_0.atomic_load(_S2).x;
    counts_0.atomic_fetch_add(_S2, uint4(_S4)).x;
    layers_0.atomic_store(int4(int(_S4)), dispatchThreadID_0.xy, dispatchThreadID_0.z);
    int _S5 = layers_0.atomic_load(dispatchThreadID_0.xy, dispatchThreadID_0.z).x;
    layers_0.atomic_fetch_max(dispatchThreadID_0.xy, dispatchThreadID_0.z, int4(_S5)).x;
}
