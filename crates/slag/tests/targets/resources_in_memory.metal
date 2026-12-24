#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Surface_0
{
    ulong color_0;
    ulong filter_0;
    ulong list_0;
    float2 scale_0;
};

struct Own_0
{
    ulong color_1;
    ulong filter_1;
};

template<typename T>
T resource_at_0(ulong number)
{
    return reinterpret_cast<thread const T&>(number);
}

[[kernel]] void computeMain(uint3 id_0 [[thread_position_in_grid]], const Surface_0 device* surfaces_0 [[buffer(0)]], const uint device* raw_0 [[buffer(1)]], packed_float4 device* result_0 [[buffer(2)]], const Own_0 device* own_0 [[buffer(3)]])
{
    uint _S2 = id_0.x;
    float2 _S3 = float2(id_0.xy);
    float4 c_0 = resource_at_0<texture2d<float, access::sample> >(surfaces_0[_S2].color_0).sample(resource_at_0<sampler>(surfaces_0[_S2].filter_0), _S3 * surfaces_0[_S2].scale_0, level(0.0f));
    resource_at_0<packed_float4 device*>(surfaces_0[_S2].list_0)[id_0.y] = c_0;
    result_0[id_0.x] = c_0 + resource_at_0<texture2d<float, access::sample> >(as_type<ulong>(uint2(*(const packed_uint2 device*)((const uchar device*)raw_0 + id_0.x * 8U)))).read(id_0.xy, uint(int(0))) + resource_at_0<texture2d<float, access::sample> >(own_0[id_0.x].color_1).sample(resource_at_0<sampler>(own_0[id_0.y].filter_1), _S3, level(0.0f));
}
