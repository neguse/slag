export
uint add(RWStructuredBuffer<uint> counts_0, uint i_0)
{
    uint old_0;
    InterlockedAdd(counts_0[i_0], 1U, old_0);
    return old_0;
}

export
void append(AppendStructuredBuffer<float2> found_0, float2 at_0)
{
    found_0.Append(at_0);
}

export
uint drawn(RWTexture2D<uint> counts_1, uint2 at_1)
{
    uint old_1;
    InterlockedMax(counts_1[at_1], at_1.x, old_1);
    return old_1;
}
