// targets: spirv metal glsl hlsl dxil
// Resources that structs name by handles.

struct Material
{
    Texture2D<float4>.Handle base;
    SamplerState.Handle sampler;
    float scale;
}

uniform Material material;
uniform Texture2D<float4>.Handle details[2];
RWStructuredBuffer<float4> colors;

float4 read(Texture2D<float4> t, float2 at)
{
    return t.SampleLevel(material.sampler, at, 0);
}

[shader("compute")]
[numthreads(4, 1, 1)]
void shade(uint3 id : SV_DispatchThreadID)
{
    float2 at = float2(id.xy) * material.scale;
    float4 c = read(material.base, at);
    c += read(*details[id.x % 2], at);
    colors[id.x] = c + material.base->Load(int3(id.xy, 0));
}
