groupshared uint alive_0;

struct Spring_0
{
    float3 center_0;
    float stiffness_0;
};

struct Settings_0
{
    Spring_0 spring_0;
    float step_0;
    uint count_0;
};

cbuffer settings_0 : register(b0)
{
    Settings_0 settings_0;
}

struct Particle_0
{
    float3 position_0;
    float age_0;
    float3 velocity_0;
    uint flags_0;
};

StructuredBuffer<Particle_0> before_0 : register(t0);

RWStructuredBuffer<Particle_0> after_0 : register(u0);

RWStructuredBuffer<uint> total_0 : register(u1);

RWByteAddressBuffer log_0 : register(u2);

struct Spring_1
{
    float3 center_1;
    float stiffness_1;
};

float3 Gravity_at_0(float3 position_1)
{
    return float3(0.0f, -9.8000001907348633f, 0.0f);
}

float3 pull_0(float3 position_2)
{
    return Gravity_at_0(position_2);
}

float3 Spring_at_0(Spring_1 this_0, float3 position_3)
{
    return (this_0.center_1 - position_3) * this_0.stiffness_1;
}

float3 pull_1(Spring_1 force_0, float3 position_4)
{
    return Spring_at_0(force_0, position_4);
}

[shader("compute")]
[numthreads(16, 1, 1)]
void step_main(uint3 id_0 : SV_DispatchThreadID, uint index_0 : SV_GroupIndex)
{
    bool _S1 = index_0 == 0U;
    if(_S1)
    {
        uint _S2;
        InterlockedExchange(alive_0, 0U, _S2);
    }
    GroupMemoryBarrierWithGroupSync();
    if(id_0.x < settings_0.count_0)
    {
        uint _S3 = id_0.x;
        float3 p_0 = before_0[_S3].position_0;
        uint p_1 = before_0[_S3].flags_0;
        Spring_1 _S4 = { settings_0.spring_0.center_0, settings_0.spring_0.stiffness_0 };
        float3 p_2 = before_0[_S3].velocity_0 + (pull_0(p_0) + pull_1(_S4, p_0)) * settings_0.step_0;
        float3 p_3 = p_0 + p_2 * settings_0.step_0;
        float p_4 = before_0[_S3].age_0 + settings_0.step_0;
        float p_5;
        float3 p_6;
        uint p_7;
        switch(p_1 & 3U)
        {
        case 0U:
            {
                p_5 = p_4;
                p_6 = p_2 * 0.5f;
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
        uint _S5 = id_0.x;
        after_0[_S5].position_0 = p_3;
        after_0[_S5].age_0 = p_5;
        after_0[_S5].velocity_0 = p_6;
        after_0[_S5].flags_0 = p_7;
        InterlockedAdd(alive_0, 1U);
    }
    GroupMemoryBarrierWithGroupSync();
    if(_S1)
    {
        uint count_1;
        InterlockedOr(alive_0, 0U, count_1);
        uint earlier_0;
        InterlockedAdd(total_0[int(0)], count_1, earlier_0);
        log_0.Store3(16U, uint3(earlier_0, count_1, asuint(settings_0.step_0)));
    }
}
