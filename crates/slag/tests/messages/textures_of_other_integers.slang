// targets: metal
// Metal has no textures of these integers, although it has others that hold the same numbers.

RWTexture2D<int64_t> wide;
Texture2D<uint8_t4> bytes;
RWTexture3D<int8_t> small;
RWStructuredBuffer<int> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void read(uint3 id : SV_DispatchThreadID)
{
    result[0] = int(wide[id.xy]) + bytes.Load(int3(id)).x + small[id];
}
