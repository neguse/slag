#version 450
#extension GL_KHR_memory_scope_semantics : require

shared uint alive_0;

struct Spring_0
{
    vec3 center_0;
    float stiffness_0;
};

struct Settings_0
{
    Spring_0 spring_0;
    float step_0;
    uint count_0;
};

layout(binding = 0)
layout(std140) uniform block_Settings_0
{
    Spring_0 spring_0;
    float step_0;
    uint count_0;
} settings_0;

struct Particle_0
{
    vec3 position_0;
    float age_0;
    vec3 velocity_0;
    uint flags_0;
};

layout(std430, binding = 1) readonly buffer StructuredBuffer_Particle_t_0
{
    Particle_0 _data[];
} before_0;

layout(std430, binding = 2) buffer StructuredBuffer_Particle_t_1
{
    Particle_0 _data[];
} after_0;

layout(std430, binding = 3) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} total_0;

layout(std430, binding = 4) buffer ByteAddressBuffer_0
{
    uint _data[];
} log_0;

struct Spring_1
{
    vec3 center_1;
    float stiffness_1;
};

vec3 Gravity_at_0(vec3 position_1)
{
    return vec3(0.0, -9.8000001907348633, 0.0);
}

vec3 pull_0(vec3 position_2)
{
    return Gravity_at_0(position_2);
}

vec3 Spring_at_0(Spring_1 this_0, vec3 position_3)
{
    return (this_0.center_1 - position_3) * this_0.stiffness_1;
}

vec3 pull_1(Spring_1 force_0, vec3 position_4)
{
    return Spring_at_0(force_0, position_4);
}

layout(local_size_x = 16, local_size_y = 1, local_size_z = 1) in;
void main()
{
    if(gl_LocalInvocationIndex == 0U)
    {
        atomicExchange(alive_0, 0U);
    }
    controlBarrier(gl_ScopeWorkgroup, gl_ScopeWorkgroup, gl_StorageSemanticsShared, gl_SemanticsAcquireRelease);
    if(gl_GlobalInvocationID.x < settings_0.count_0)
    {
        uint _S1 = gl_GlobalInvocationID.x;
        vec3 p_0 = before_0._data[_S1].position_0;
        uint p_1 = before_0._data[_S1].flags_0;
        vec3 p_2 = before_0._data[_S1].velocity_0 + (pull_0(p_0) + pull_1(Spring_1(settings_0.spring_0.center_0, settings_0.spring_0.stiffness_0), p_0)) * settings_0.step_0;
        vec3 p_3 = p_0 + p_2 * settings_0.step_0;
        float p_4 = before_0._data[_S1].age_0 + settings_0.step_0;
        float p_5;
        vec3 p_6;
        uint p_7;
        switch(p_1 & 3U)
        {
        case 0U:
            {
                p_5 = p_4;
                p_6 = p_2 * 0.5;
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
                p_5 = 0.0;
                p_6 = p_2;
                p_7 = p_1;
                break;
            }
        }
        uint _S2 = gl_GlobalInvocationID.x;
        after_0._data[_S2].position_0 = p_3;
        after_0._data[_S2].age_0 = p_5;
        after_0._data[_S2].velocity_0 = p_6;
        after_0._data[_S2].flags_0 = p_7;
        atomicAdd(alive_0, 1U);
    }
    controlBarrier(gl_ScopeWorkgroup, gl_ScopeWorkgroup, gl_StorageSemanticsShared, gl_SemanticsAcquireRelease);
    if(gl_LocalInvocationIndex == 0U)
    {
        uint count_1 = atomicOr(alive_0, 0U);
        uint earlier_0 = atomicAdd(total_0._data[0], count_1);
        uvec3 _S3 = uvec3(earlier_0, count_1, floatBitsToUint(settings_0.step_0));
        log_0._data[4U] = _S3.x;
        log_0._data[5U] = _S3.y;
        log_0._data[6U] = _S3.z;
    }
}
