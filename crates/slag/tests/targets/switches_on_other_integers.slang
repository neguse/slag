// targets: spirv glsl metal hlsl dxil
// GLSL has a `switch` only for integers of 32 bits.
enum Kind : uint64_t
{
    Near = 1,
    Far = 0x500000000,
}
StructuredBuffer<int64_t> wide;
StructuredBuffer<uint16_t> narrow;
StructuredBuffer<Kind> kinds;
RWStructuredBuffer<int> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void choose(uint3 id : SV_DispatchThreadID)
{
    uint i = id.x;
    switch (wide[i])
    {
    case 1:
    case -7:
        result[0] = 1;
        break;
    case 0x100000000ll:
        result[0] = 2;
        break;
    default:
        result[0] = 3;
        break;
    }
    switch (narrow[i])
    {
    case 65535:
        result[1] = 1;
        break;
    case 2:
        result[1] = 2;
        break;
    }
    switch (kinds[i])
    {
    case Kind.Near:
        result[2] = 1;
        break;
    case Kind.Far:
        result[2] = 2;
        break;
    }
}
