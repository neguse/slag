// Writes of some components of a texel. The others stay, also those that the type of the texture lacks.
cbuffer Choice { uint chosen; }
RWTexture2D<float3> colors;
RWTexture2D<float4> all;
RWTexture2D<float> depths;

void lighten(inout float x)
{
    x += 1;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void paint(uint3 id : SV_DispatchThreadID)
{
    colors[id.xy].y = 0.5;
    // No component may have this number, and then nothing is written.
    colors[id.xy][chosen] = 0.25;
    all[id.xy].zx[chosen] = 0.75;
    lighten(all[id.xy].w);
    // Here the source writes the whole texel. What the type lacks gets the values that the target usually has.
    colors[id.yx] = float3(id);
    depths[id.xy].x = 1;
}
