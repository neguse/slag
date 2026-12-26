groupshared float shared_weight_0;

groupshared uint taken_0;

struct Job_0
{
    uint kind_0;
    float weight_0;
};

RWStructuredBuffer<Job_0> jobs_0 : register(u1);

RWStructuredBuffer<uint> state_0 : register(u2);

RWStructuredBuffer<float> results_0 : register(u3);

[shader("compute")]
[numthreads(8, 1, 1)]
void work(uint3 id_0 : SV_DispatchThreadID, uint at_0 : SV_GroupIndex)
{
    if(at_0 == 0U)
    {
        shared_weight_0 = jobs_0[id_0.x].weight_0;
        GroupMemoryBarrier();
        uint _S1;
        InterlockedExchange(taken_0, 1U, _S1);
        jobs_0[id_0.x + 8U].kind_0 = 7U;
        DeviceMemoryBarrier();
        uint _S2;
        InterlockedExchange(state_0[1L], 1U, _S2);
    }
    else
    {
        uint _S3;
        InterlockedOr(taken_0, 0U, _S3);
        GroupMemoryBarrier();
        if(_S3 != 0U)
        {
            results_0[id_0.x] = shared_weight_0;
        }
    }
    DeviceMemoryBarrier();
    uint _S4;
    InterlockedExchange(state_0[int(0)], 2U, _S4);
    DeviceMemoryBarrier();
    if(_S4 == 1U)
    {
        DeviceMemoryBarrier();
        uint _S5;
        InterlockedCompareExchange(state_0[2L], 3U, 4U, _S5);
        DeviceMemoryBarrier();
        jobs_0[int(0)].kind_0 = _S5;
    }
    InterlockedAdd(state_0[3L], 1U);
    if(at_0 == 1U)
    {
        DeviceMemoryBarrier();
    }
}

float4 paint() : SV_Target
{
    uint _S6;
    InterlockedOr(state_0[1L], 0U, _S6);
    DeviceMemoryBarrier();
    if(_S6 == 0U)
    {
        discard;
    }
    return (float4)jobs_0[8L].weight_0;
}
