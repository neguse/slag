// Metal hands the distances only to the rasterizer. A struct of both stages can hold them, and only one field is read here.

struct Vertex
{
    float4 place : SV_Position;
    float below : SV_ClipDistance;
    float behind : SV_CullDistance;
    float4 color : COLOR;
}

[noinline]
float4 fade(Vertex v)
{
    return v.color * saturate(v.below);
}

[shader("pixel")]
float4 paint(Vertex v) : SV_Target
{
    return fade(v);
}
