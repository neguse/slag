#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Job_natural_0
{
    packed_float3 at_0;
    uint kind_0;
};

[[kernel]] void main_0(uint3 id_0 [[thread_position_in_grid]], const Job_natural_0 device* todo_0 [[buffer(0)]], Job_natural_0 device* later_elements_0 [[buffer(1)]], uint device* kinds_0 [[buffer(4)]], uint device* later_counter_0 [[buffer(2)]])
{
    uint _S2 = id_0.x;
    float3 job_0 = float3(todo_0[_S2].at_0);
    uint job_1 = todo_0[_S2].kind_0;
    kinds_0[id_0.x] = job_1;
    if(job_1 > 1U)
    {
        uint job_2 = job_1 - 1U;
        uint _S3 = atomic_fetch_add_explicit((atomic_uint device*)&later_counter_0[0U], 1U, memory_order_relaxed);
        later_elements_0[_S3].at_0 = job_0;
        later_elements_0[_S3].kind_0 = job_2;
    }
}
