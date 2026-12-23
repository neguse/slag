// targets: spirv glsl hlsl
// Triangles that a function gives one vertex at a time, once for each of two layers.

struct Corner
{
    float4 place : SV_Position;
    float2 uv : TEXCOORD0;
    nointerpolation uint id : ID;
};

struct Shown
{
    float4 place : SV_Position;
    float3 color : COLOR;
    uint layer : SV_RenderTargetArrayIndex;
};

float4x4 view;

void give(inout TriangleStream<Shown> to, Corner from, uint layer)
{
    Shown s;
    s.place = mul(view, from.place);
    s.color = float3(from.uv, from.id);
    s.layer = layer;
    to.Append(s);
}

[shader("geometry")]
[maxvertexcount(6)]
[instance(2)]
void layers(
    triangle Corner corners[3],
    uint primitive : SV_PrimitiveID,
    uint layer : SV_GSInstanceID,
    inout TriangleStream<Shown> to)
{
    for (int i = 0; i < 3; i++)
        give(to, corners[i], layer);
    to.RestartStrip();
    if (primitive == 0)
        for (int i = 2; i >= 0; i--)
            give(to, corners[i], layer);
}

[shader("geometry")]
[maxvertexcount(1)]
void centers(lineadj float4 ends[4] : SV_Position, inout PointStream<Shown> to)
{
    Shown s = {};
    s.place = (ends[1] + ends[2]) / 2;
    to.Append(s);
}
