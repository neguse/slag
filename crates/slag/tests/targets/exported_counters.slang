// targets: metal hlsl-6.6
// Other code hands buffers to these functions that threads change at the same time.

export uint add(RWStructuredBuffer<uint> counts, uint i)
{
    uint old;
    InterlockedAdd(counts[i], 1, old);
    return old;
}
// Metal has no such buffer, so its counter is one more.
export void append(AppendStructuredBuffer<float2> found, float2 at) { found.Append(at); }
export uint drawn(RWTexture2D<uint> counts, uint2 at)
{
    uint old;
    InterlockedMax(counts[at], at.x, old);
    return old;
}
