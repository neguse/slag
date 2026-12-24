// targets: spirv glsl hlsl metal dxil
// Resources whose accesses follow the order in which the primitives were drawn.

RasterizerOrderedTexture2D<float4> layers;
RasterizerOrderedStructuredBuffer<uint> counts;
RasterizerOrderedByteAddressBuffer bytes;
RasterizerOrderedBuffer<float4> totals;

[shader("fragment")]
float4 blend(float4 color : COLOR, float4 at : SV_Position) : SV_Target
{
    uint2 p = uint2(at.xy);
    if (color.a == 0)
        return layers[p];
    counts[p.x] += 1;
    bytes.Store(4 * p.y, counts[p.x]);
    totals[p.x] += color;
    float4 all = layers[p] * (1 - color.a) + color;
    layers[p] = all;
    return all;
}
