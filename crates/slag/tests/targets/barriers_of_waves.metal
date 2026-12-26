#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct pixelInput_0
{
    [[flat]] uint i_0 [[user(NUMBER)]];
};

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

[[fragment]] pixelOutput_0 fragment_0(pixelInput_0 _S1 [[stage_in]], uint waveLaneIndex_0 [[thread_index_in_simdgroup]], uint device* counts_0 [[buffer(0)]])
{
    counts_0[_S1.i_0] = waveLaneIndex_0;
    simdgroup_barrier(mem_flags::mem_device | mem_flags::mem_texture);
    return pixelOutput_0{ float4(float(counts_0[_S1.i_0 ^ 1U])) };
}

[[kernel]] void compute(uint i_1 [[thread_index_in_threadgroup]], uint device* counts_0 [[buffer(0)]])
{
    counts_0[i_1] = i_1;
    simdgroup_barrier(mem_flags::mem_device | mem_flags::mem_threadgroup | mem_flags::mem_texture);
    counts_0[i_1 + 4U] = counts_0[i_1 ^ 1U];
}
