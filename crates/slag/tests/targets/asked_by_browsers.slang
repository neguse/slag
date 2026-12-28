// targets: wgsl
// Browsers refuse a plain translation of these, although WGSL can do both.
RWStructuredBuffer<uint> results;
groupshared uint total;

// With copies of the arguments, what other threads write would be lost.
[noinline]
uint adds(__ref uint to, __ref uint from)
{
    to += 1;
    return from;
}

[shader("compute")]
[numthreads(8, 1, 1)]
void sums(uint i : SV_GroupIndex)
{
    // Only the lanes that come here count, as in HLSL.
    if (i > 2)
        results[i] = WaveActiveSum(i);
    results[8 + i] = adds(total, total);
}
