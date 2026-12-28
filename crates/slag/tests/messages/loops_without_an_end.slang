// targets: wgsl hlsl-6.6
RWStructuredBuffer<uint> numbers;

[noinline]
uint search(uint k)
{
    // The search has an end, and what follows never begins.
    while (numbers[k] != 0)
        k++;
    for (;;)
        numbers[k]++;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void count(uint3 id : SV_DispatchThreadID)
{
    numbers[0] = search(id.x);
}

[shader("compute")]
[numthreads(1, 1, 1)]
void wait(uint3 id : SV_DispatchThreadID)
{
    // Something leads out of this one.
    for (;;)
        if (numbers[id.x]++ > 9)
            return;
}
