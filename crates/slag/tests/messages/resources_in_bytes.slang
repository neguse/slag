// targets: spirv metal glsl hlsl
// Only Metal can keep a resource in memory, so elsewhere a buffer of bytes cannot give one.
struct Mixed { StructuredBuffer<float> from; float scale; }
RWByteAddressBuffer bytes;
RWStructuredBuffer<float> result;
StructuredBuffer<float> given;

[shader("compute")]
[numthreads(1, 1, 1)]
void compute()
{
    StructuredBuffer<float> one = bytes.Load<StructuredBuffer<float> >(0);
    result[0] = one[0];
    Mixed both = bytes.Load<Mixed>(16);
    result[1] = both.from[0] * both.scale;
    // Nobody asks for the resource here.
    result[2] = bytes.Load<Mixed>(32).scale;
    bytes.Store(48, given);
}
