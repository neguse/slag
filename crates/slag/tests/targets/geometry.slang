// targets: spirv glsl hlsl dxil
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

struct End
{
    float4 place : SV_Position;
}

[shader("geometry")]
[maxvertexcount(1)]
void centers(lineadj End ends[4], inout PointStream<Shown> to)
{
    Shown s = {};
    s.place = (ends[1].place + ends[2].place) / 2;
    to.Append(s);
}
