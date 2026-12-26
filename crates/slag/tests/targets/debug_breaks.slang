// targets: hlsl-6.10 dxil-6.10
// Older shader models have no way to stop a debugger, and there the program goes on.

RWStructuredBuffer<uint> results;

[shader("compute")]
[numthreads(1, 1, 1)]
void compute(uint i : SV_DispatchThreadID)
{
    if (results[i] == 0)
        debugBreak();
    results[i] = 1;
}
