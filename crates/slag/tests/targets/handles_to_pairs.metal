#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

template<typename T>
T resource_at_0(ulong number)
{
    return reinterpret_cast<thread const T&>(number);
}

struct Object_natural_0
{
    packed_ulong2 picture_3;
    ulong plain_0;
};

float4 pick_0(ulong picture_0, ulong picture_1, ulong picture_2)
{
    return resource_at_0<texture2d<float, access::sample> >(picture_0).sample(resource_at_0<sampler>(picture_1), float2(0.5f), level(0.0f));
}

[[kernel]] void gather(uint3 id_0 [[thread_position_in_grid]], const Object_natural_0 device* objects_0 [[buffer(0)]], packed_float4 device* colors_0 [[buffer(1)]])
{
    uint _S2 = id_0.x;
    ulong2 _S3 = ulong2(objects_0[_S2].picture_3);
    colors_0[id_0.x] = pick_0(_S3.x, _S3.y, _S3.y) + resource_at_0<texture2d<float, access::sample> >(objects_0[_S2].plain_0).read(uint2(int2(int(0))), uint(int(0)));
}
