RWStructuredBuffer<uint> results_0 : register(u0);

[shader("compute")]
[numthreads(1, 1, 1)]
void compute(uint3 i_0 : SV_DispatchThreadID)
{
    uint i_1 = i_0.x;
    if(results_0[i_1] == 0U)
    {
        DebugBreak();
    }
    results_0[i_1] = 1U;
}
