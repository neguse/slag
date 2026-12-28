// targets: wgsl
RWStructuredBuffer<float4> points;
RWByteAddressBuffer bytes;
[format("rgba8")]
RWTexture2D<float4> picture;
StructuredBuffer<float4> fixed;

float4 point(uint k) { return points[k]; }

// Reading counts, too.
[shader("vertex")]
float4 reads(uint id : SV_VertexID) : SV_Position { return point(id); }

[shader("vertex")]
float4 raw(uint id : SV_VertexID) : SV_Position { return bytes.Load<float4>(id * 16); }

[shader("vertex")]
float4 paints(uint id : SV_VertexID) : SV_Position
{
    picture[uint2(id, 0)] = 1.0;
    return fixed[id];
}

[shader("fragment")]
float4 may(float4 at : SV_Position) : SV_Target
{
    picture[uint2(at.xy)] = points[0];
    return point(1);
}
