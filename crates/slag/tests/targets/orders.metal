#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Job_0
{
    uint kind_0;
    float weight_0;
};

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

[[kernel]] void work(uint3 id_0 [[thread_position_in_grid]], uint at_0 [[thread_index_in_threadgroup]], Job_0 device* jobs_0 [[buffer(0)]], uint device* state_0 [[buffer(1)]], float device* results_0 [[buffer(2)]])
{
    threadgroup float shared_weight_0;
    threadgroup uint taken_0;
    if(at_0 == 0U)
    {
        shared_weight_0 = jobs_0[id_0.x].weight_0;
        atomic_thread_fence(mem_flags::mem_threadgroup, memory_order_seq_cst, thread_scope_threadgroup);
        atomic_store_explicit((atomic_uint threadgroup*)&taken_0, 1U, memory_order_relaxed);
        jobs_0[id_0.x + 8U].kind_0 = 7U;
        atomic_thread_fence(mem_flags::mem_device, memory_order_seq_cst, thread_scope_device);
        atomic_store_explicit((atomic_uint device*)&state_0[int(1)], 1U, memory_order_relaxed);
    }
    else
    {
        uint _S2 = atomic_load_explicit((atomic_uint threadgroup*)&taken_0, memory_order_relaxed);
        atomic_thread_fence(mem_flags::mem_threadgroup, memory_order_seq_cst, thread_scope_threadgroup);
        if(_S2 != 0U)
        {
            results_0[id_0.x] = shared_weight_0;
        }
    }
    atomic_thread_fence(mem_flags::mem_device, memory_order_seq_cst, thread_scope_device);
    uint _S3 = atomic_exchange_explicit((atomic_uint device*)&state_0[int(0)], 2U, memory_order_relaxed);
    atomic_thread_fence(mem_flags::mem_device, memory_order_seq_cst, thread_scope_device);
    if(_S3 == 1U)
    {
        atomic_thread_fence(mem_flags::mem_device, memory_order_seq_cst, thread_scope_device);
        uint _S4;
        _S4 = 3U;
        while(!atomic_compare_exchange_weak_explicit((atomic_uint device*)&state_0[int(2)], &_S4, 4U, memory_order_relaxed, memory_order_relaxed) && _S4 == 3U)
        {
        }
        atomic_thread_fence(mem_flags::mem_device, memory_order_seq_cst, thread_scope_device);
        jobs_0[int(0)].kind_0 = _S4;
    }
    atomic_fetch_add_explicit((atomic_uint device*)&state_0[int(3)], 1U, memory_order_relaxed);
    if(at_0 == 1U)
    {
        atomic_thread_fence(mem_flags::mem_device | mem_flags::mem_texture, memory_order_seq_cst, thread_scope_device);
    }
}

[[fragment]] pixelOutput_0 paint(Job_0 device* jobs_0 [[buffer(0)]], uint device* state_0 [[buffer(1)]])
{
    uint _S6 = atomic_load_explicit((atomic_uint device*)&state_0[int(1)], memory_order_relaxed);
    atomic_thread_fence(mem_flags::mem_device, memory_order_seq_cst, thread_scope_device);
    if(_S6 == 0U)
    {
        discard_fragment();
    }
    return pixelOutput_0{ float4(jobs_0[int(8)].weight_0) };
}
