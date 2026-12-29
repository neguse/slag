#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

[[kernel]] void main_0(uint3 id_0 [[thread_position_in_grid]], texture2d<float, access::sample> image_0 [[texture(0)]], texture2d_array<float, access::sample> layers_0 [[texture(1)]], depth2d<float, access::sample> depth_0 [[texture(2)]], sampler near_0 [[sampler(0)]], sampler compares_0 [[sampler(1)]], const packed_int2 device* offsets_0 [[buffer(0)]], packed_float4 device* result_0 [[buffer(1)]])
{
    float2 at_0 = float2(id_0.xy) / float2(64.0f);
    float2 _S2 = float2(uint2(image_0.get_width(), image_0.get_height()));
    result_0[int(0)] = image_0.gather(near_0, at_0 + float2(int2(offsets_0[id_0.x])) / _S2, int2(0), component::y);
    float3 _S3 = float3(at_0 + float2(int2(offsets_0[id_0.y])) / float2(uint3(layers_0.get_width(), layers_0.get_height(), layers_0.get_array_size()).xy), 2.0f);
    result_0[int(1)] = layers_0.gather(near_0, _S3.xy, uint(rint(_S3.z)));
    result_0[int(2)] = depth_0.gather_compare(compares_0, at_0 + float2(int2(offsets_0[id_0.z])) / float2(uint2(depth_0.get_width(), depth_0.get_height())), 0.5f);
    result_0[int(3)] = image_0.gather(near_0, at_0 + float2(12.0f, -20.0f) / _S2);
    result_0[int(4)] = float4(image_0.gather(near_0, at_0 + float2(0.0f, 1.0f) / _S2).w, image_0.gather(near_0, at_0 + float2(7.0f, -8.0f) / _S2).w, image_0.gather(near_0, at_0 + float2(8.0f, 0.0f) / _S2).w, image_0.gather(near_0, at_0 + float2(-3.0f, 2.0f) / _S2).w);
    result_0[int(5)] = image_0.gather(near_0, at_0, int2(id_0.xy & uint2(7U)));
    int k_0 = int(0);
    for(;;)
    {
        if(!(k_0 < int(4)))
        {
            break;
        }
        result_0[int(6)] = float4(result_0[int(6)]) + image_0.gather(near_0, at_0, int2(k_0, k_0 - int(2)));
        k_0 = k_0 + int(1);
    }
}
