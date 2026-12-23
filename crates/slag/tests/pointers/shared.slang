// Parameters that refer to `groupshared` memory. `validate.py` does not find this file, because not every target can compile it.

groupshared int numbers[16];
groupshared float4 sums;
RWStructuredBuffer<float> result;

void fill(groupshared int[16] all, int from, int to)
{
    for (int i = from; i < to; i++)
        all[i] = i;
}

int total(const groupshared int[16] all)
{
    int sum = 0;
    for (int i = 0; i < 16; i++)
        sum += all[i];
    return sum;
}

void add(groupshared float at, float x)
{
    at += x;
}

[numthreads(4, 1, 1)]
void compute_main(uint3 id : SV_GroupThreadID, uint index : SV_GroupIndex)
{
    fill(numbers, int(index) * 4, int(index) * 4 + 4);
    GroupMemoryBarrierWithGroupSync();
    if (index == 0)
        add(sums.y, total(numbers));
    int old;
    InterlockedAdd(numbers[id.x], 1, old);
    result[id.x] = sums.y + old;
}
