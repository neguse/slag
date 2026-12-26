// targets: hlsl dxil
// Direct3D hands on values of the hardware like those of the program, until the last stage before the rasterizer.

struct Corner
{
    float4 place : SV_Position;
    uint layer : SV_RenderTargetArrayIndex;
    uint port : SV_ViewportArrayIndex;
};
struct Factors
{
    float edges[3] : SV_TessFactor;
    float inside : SV_InsideTessFactor;
    float4 middle : SV_Position;
    uint layer : SV_RenderTargetArrayIndex;
};
struct Drawn
{
    Corner corner;
    bool front : SV_IsFrontFace;
};

[shader("vertex")]
Corner place(float4 at : AT, uint i : SV_InstanceID)
{
    return { at, i, i + 1 };
}

Factors fold(InputPatch<Corner, 3> from)
{
    return { { 1, 2, 3 }, 4, from[0].place, from[1].layer };
}

[shader("hull")]
[domain("tri")]
[partitioning("integer")]
[outputtopology("triangle_cw")]
[outputcontrolpoints(3)]
[patchconstantfunc("fold")]
Corner shape(InputPatch<Corner, 3> from, uint i : SV_OutputControlPointID)
{
    return from[i];
}

[shader("geometry")]
[maxvertexcount(3)]
void strip(triangle Corner from[3], inout TriangleStream<Drawn> to)
{
    for (int i = 0; i < 3; i++)
        to.Append({ from[i], from[0].layer > 2 });
}

[shader("fragment")]
float4 shade(Drawn d) : SV_Target
{
    return d.front ? float4(d.corner.layer, d.corner.port, 0, 1) : 0;
}
