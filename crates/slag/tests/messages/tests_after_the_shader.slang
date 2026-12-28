// targets: wgsl
RWStructuredBuffer<uint> seen;
RWTexture2D<float4> trace;
Texture2D<float4> image;
SamplerState smooth;

// Nobody can tell here when the tests run.
[shader("fragment")]
[earlydepthstencil]
float4 colors(float2 at : TEXCOORD) : SV_Target
{
    return image.Sample(smooth, at);
}

[shader("fragment")]
[earlydepthstencil]
float4 marks(float4 at : SV_Position) : SV_Target
{
    seen[uint(at.x)] = 1;
    return at;
}

[shader("fragment")]
[earlydepthstencil]
float4 paints(float4 at : SV_Position) : SV_Target
{
    trace[uint2(at.xy)] = at;
    return at;
}

[shader("fragment")]
[earlydepthstencil]
float4 cuts(float4 at : SV_Position) : SV_Target
{
    if (at.x < 4.0)
        discard;
    return at;
}

struct Point
{
    float4 color : SV_Target;
    float depth : SV_Depth;
};
[shader("fragment")]
[earlydepthstencil]
Point moves(float4 at : SV_Position)
{
    return { at, at.x };
}
