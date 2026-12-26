// targets: hlsl dxil
// Direct3D knows normalized texels only as numbers with 32 bits, but the program calculates with 16.

Texture2D<unorm half4> colour;
Texture2D<snorm half2> slope[2];
SamplerState smooth;
RWTexture2D<unorm half4> result;
RWStructuredBuffer<uint> codes;

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    uint code;
    half4 c = colour.Load(int3(id), int2(1, 0), code);
    half2 s = slope[id.x & 1].SampleLevel(smooth, float2(id.xy) / 256, 0);
    half4 near = colour.GatherRed(smooth, float2(id.xy) / 256);
    result[id.xy] = c * s.x + near * s.y + result[id.xy];
    codes[id.x] = code;
}
