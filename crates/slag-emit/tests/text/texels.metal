#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

[[kernel]] void main_cs(texture2d<float, access::read_write> both_0 [[texture(0)]], texture2d<float, access::write> written_0 [[texture(1)]], texture2d<uint, access::read_write> counts_0 [[texture(2)]], texture2d_array<int, access::read_write> layers_0 [[texture(3)]], const uint device* ids_0 [[buffer(0)]])
{
    uint3 _S2 = uint3(*(const packed_uint3 device*)((const uchar device*)ids_0 + 0U));
    uint2 _S3 = _S2.xy;
    float _S4 = both_0.read(_S3).x;
    both_0.fence();
    both_0.write(float4(1.0f, 0.0f, 0.0f, 0.0f), _S3);
    both_0.fence();
    written_0.write(float4(_S4 + both_0.read(_S3).x, 0.0f, 0.0f, 0.0f), _S3);
    counts_0.atomic_store(uint4(3U), _S3);
    uint _S5 = counts_0.atomic_load(_S3).x;
    counts_0.atomic_fetch_add(_S3, uint4(_S5)).x;
    layers_0.atomic_store(int4(int(_S5)), _S2.xy, _S2.z);
    int _S6 = layers_0.atomic_load(_S2.xy, _S2.z).x;
    layers_0.atomic_fetch_max(_S2.xy, _S2.z, int4(_S6)).x;
}
