struct Corner_0
{
    float4 place_0 : SV_Position;
    uint layer_0 : SV_RenderTargetArrayIndex;
    uint port_0 : SV_ViewportArrayIndex;
};

struct Corner_1
{
    float4 place_1 : SV_Position;
    uint layer_1 : SV_RenderTargetArrayIndex;
    uint port_1 : SV_ViewportArrayIndex;
};

struct Factors_0
{
    float edges_0[3L] : SV_TessFactor;
    float inside_0 : SV_InsideTessFactor;
    float4 middle_0 : SV_Position;
    uint layer_2 : SV_RenderTargetArrayIndex;
};

static const float _S2[3L] = { 1.0f, 2.0f, 3.0f };

struct Corner_2
{
    float4 place_2 : SV_Position;
    uint layer_3 : SV_RenderTargetArrayIndex;
    uint port_2 : SV_ViewportArrayIndex;
};

struct Drawn_0
{
    float4 corner_place_0 : SV_Position;
    uint corner_layer_0 : SV_RenderTargetArrayIndex;
    uint corner_port_0 : SV_ViewportArrayIndex;
    bool front_0 : SV_IsFrontFace;
};

struct Drawn_1
{
    float4 corner_place_1 : SV_Position;
    uint corner_layer_1 : SV_RenderTargetArrayIndex;
    uint corner_port_1 : SV_ViewportArrayIndex;
    bool front_1 : SV_IsFrontFace;
};

Corner_0 place(float4 at_0 : AT, uint i_0 : SV_InstanceID)
{
    Corner_0 _S1 = { at_0, i_0, i_0 + 1U };
    return _S1;
}

Factors_0 fold_0(InputPatch<Corner_1, 3> from_0)
{
    Factors_0 _S3 = { _S2, 4.0f, from_0[int(0)].place_1, from_0[1L].layer_1 };
    return _S3;
}

[shader("hull")]
[domain("tri")]
[partitioning("integer")]
[outputcontrolpoints(3)]
[patchconstantfunc("fold_0")]
[outputtopology("triangle_cw")]
Corner_1 shape(InputPatch<Corner_1, 3> from_1, uint i_1 : SV_OutputControlPointID)
{
    return from_1[i_1];
}

[shader("geometry")]
[maxvertexcount(3)]
void strip(triangle Corner_2 from_2[3L], inout TriangleStream<Drawn_0> to_0)
{
    int i_2 = int(0);
    for(;;)
    {
        if(!(i_2 < 3L))
        {
            break;
        }
        Corner_2 _S4 = from_2[i_2];
        Drawn_0 _S5 = { _S4.place_2, _S4.layer_3, _S4.port_2, from_2[int(0)].layer_3 > 2U };
        to_0.Append(_S5);
        i_2 = i_2 + 1L;
    }
}

float4 shade(Drawn_1 d_0) : SV_Target
{
    float4 _S6;
    if(d_0.front_1)
    {
        _S6 = float4(float(d_0.corner_layer_1), float(d_0.corner_port_1), 0.0f, 1.0f);
    }
    else
    {
        _S6 = (float4)0.0f;
    }
    return _S6;
}
