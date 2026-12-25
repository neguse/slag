// targets: spirv glsl
// Textures of integers with 8 and 16 bits. GLSL reads and writes them as numbers with 32 bits.

Texture2D<uint16_t4> colors;
Texture2D<int16_t> heights;
Texture2D<uint8_t4> bytes;
Texture2D<half4> halves;
RWTexture2D<uint16_t2> pairs;
RWTexture2D<uint8_t4> image;
SamplerState smooth;
RWStructuredBuffer<uint> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void run(uint3 id : SV_DispatchThreadID)
{
    uint16_t4 color = colors.Load(int3(id)) + colors.GatherRed(smooth, float2(0));
    int16_t height = heights.SampleLevel(smooth, float2(0), 0);
    int16_t4 around = heights.Gather(smooth, float2(0));
    uint16_t2 pair = pairs[id.xy];
    pairs[id.xy] = pair + color.xy;
    uint8_t4 texel = image[id.xy];
    image[id.xy] = texel + bytes.Load(int3(id));
    result[0] = dot(uint4(color) + uint4(int4(around) + height) + uint4(texel) + pair.x, 1);
    result[1] = uint(halves.Gather(smooth, float2(0)).x);
}
