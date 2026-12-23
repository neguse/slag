#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Spring_0
{
    float3 center_0;
    float stiffness_0;
};

struct Spring_1
{
    float3 center_1;
    float stiffness_1;
};

struct Settings_0
{
    Spring_1 spring_0;
    float step_0;
    uint count_0;
};

struct Particle_0
{
    packed_float3 position_4;
    float age_0;
    packed_float3 velocity_0;
    uint flags_0;
};

void InterlockedAdd_0(uint dest_0, uint value_0, uint thread* original_value_0, uint device* log_0)
{
    uint _S1 = atomic_fetch_add_explicit((atomic_uint device*)(uint device*)((uchar device*)log_0 + dest_0), value_0, memory_order_relaxed);
    *original_value_0 = _S1;
}

float3 at_0(float3 position_0)
{
    return float3(0.0f, -9.8000001907348633f, 0.0f);
}

float3 pull_0(float3 position_1)
{
    return at_0(position_1);
}

float3 at_1(Spring_0 this_0, float3 position_2)
{
    return (this_0.center_0 - position_2) * float3(this_0.stiffness_0);
}

float3 pull_1(Spring_0 force_0, float3 position_3)
{
    return at_1(force_0, position_3);
}

[[kernel]] void step_main(uint3 id_0 [[thread_position_in_grid]], uint index_0 [[thread_index_in_threadgroup]], Settings_0 constant* settings_0 [[buffer(0)]], const Particle_0 device* before_0 [[buffer(1)]], Particle_0 device* after_0 [[buffer(2)]], uint device* log_0 [[buffer(3)]])
{
    threadgroup uint alive_0;
    if(index_0 == 0U)
    {
        alive_0 = 0U;
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    if(id_0.x < settings_0->count_0)
    {
        uint _S3 = id_0.x;
        float3 p_0 = float3(before_0[_S3].position_4);
        uint p_1 = before_0[_S3].flags_0;
        float3 p_2 = float3(before_0[_S3].velocity_0) + (pull_0(p_0) + pull_1(Spring_0{ settings_0->spring_0.center_1, settings_0->spring_0.stiffness_1 }, p_0)) * float3(settings_0->step_0);
        float3 p_3 = p_0 + p_2 * float3(settings_0->step_0);
        float p_4 = before_0[_S3].age_0 + settings_0->step_0;
        float p_5;
        float3 p_6;
        uint p_7;
        switch(p_1 & 3U)
        {
        case 0U:
            {
                p_5 = p_4;
                p_6 = p_2 * float3(0.5f);
                p_7 = p_1;
                break;
            }
        case 1U:
        case 2U:
            {
                p_5 = p_4;
                p_6 = p_2;
                p_7 = p_1 | 4U;
                break;
            }
        default:
            {
                p_5 = 0.0f;
                p_6 = p_2;
                p_7 = p_1;
                break;
            }
        }
        uint _S4 = id_0.x;
        after_0[_S4].position_4 = p_3;
        after_0[_S4].age_0 = p_5;
        after_0[_S4].velocity_0 = p_6;
        after_0[_S4].flags_0 = p_7;
        atomic_fetch_add_explicit((atomic_uint threadgroup*)&alive_0, 1U, memory_order_relaxed);
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    if(index_0 == 0U)
    {
        uint earlier_0;
        InterlockedAdd_0(0U, alive_0, &earlier_0, log_0);
        *(packed_uint3 device*)((uchar device*)log_0 + 16U) = uint3(earlier_0, alive_0, as_type<uint>(settings_0->step_0));
    }
}
