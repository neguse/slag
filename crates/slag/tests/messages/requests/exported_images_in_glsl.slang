// A parameter cannot say what format the image has, and only `main` keeps the order of the pixels.

export uint counted(RWTexture2D<uint> counts, uint2 at)
{
    uint old;
    InterlockedAdd(counts[at], 1, old);
    return old;
}
RasterizerOrderedTexture2D<float4> ordered;
export void adds(uint2 at) { ordered[at] += 1; }
