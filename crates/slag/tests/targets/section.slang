// targets: spirv glsl
// The program says itself where the ordered part begins and ends.

RasterizerOrderedTexture2D<float4> layers;

float4 exchange(uint2 p, float4 color)
{
    beginInvocationInterlock();
    float4 old = layers[p];
    layers[p] = color;
    endInvocationInterlock();
    return old;
}

[shader("fragment")]
float4 swap(float4 color : COLOR, float4 at : SV_Position) : SV_Target
{
    return exchange(uint2(at.xy), sqrt(color));
}
