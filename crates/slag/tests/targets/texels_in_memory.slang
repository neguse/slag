// targets: glsl spirv
// The function of GLSL gives the texel through an argument, and what it returns says whether there was memory for it.

RWTexture2DMS<float4, 4> samples;
[format("r16ui")] RWTexture2DArray<uint16_t> layers;
[format("rg32f")] RWTexture3D<float2> pairs;
RWStructuredBuffer<float4> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void main(int3 id : SV_DispatchThreadID)
{
    uint a, b, c;
    result[0] = samples.Load(id.xy, id.z, int2(1, 0), a) * a;
    result[1] = layers.Load(id, int3(1), b) * b;
    pairs.Load(id, int3(1, 2, 3), c);
    result[2] = c;
}
