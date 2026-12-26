#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

[[fragment]] pixelOutput_0 fragment_0(float4 at_0 [[position]], uint device* counts_0 [[buffer(0)]], texture2d<float, access::write> painted_0 [[texture(0)]])
{
    counts_0[int(0)] = 1U;
    painted_0.write(float4(1.0f), uint2(at_0.xy));
    threadgroup_barrier(mem_flags::mem_device | mem_flags::mem_texture);
    threadgroup_barrier(mem_flags::mem_device | mem_flags::mem_texture);
    return pixelOutput_0{ float4(float(counts_0[int(1)])) };
}

[[kernel]] void compute(uint i_0 [[thread_index_in_threadgroup]], uint device* counts_0 [[buffer(0)]])
{
    counts_0[i_0] = 1U;
    threadgroup_barrier(mem_flags::mem_device | mem_flags::mem_threadgroup | mem_flags::mem_texture);
    counts_0[i_0 + 4U] = counts_0[i_0 ^ 1U];
}
