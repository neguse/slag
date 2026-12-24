struct GlobalParams_0
{
    float4 view_0[4L];
};

cbuffer globalParams_0 : register(b0)
{
    GlobalParams_0 globalParams_0;
}

struct Corner_0
{
    float4 place_0 : SV_Position;
    float2 uv_0 : TEXCOORD;
    nointerpolation uint id_0 : ID;
};

struct Shown_0
{
    float4 place_1 : SV_Position;
    float3 color_0 : COLOR;
    uint layer_1 : SV_RenderTargetArrayIndex;
};

struct End_0
{
    float4 place_2 : SV_Position;
};

struct Shown_1
{
    float4 place_3 : SV_Position;
    float3 color_1 : COLOR;
    uint layer_2 : SV_RenderTargetArrayIndex;
};

[shader("geometry")]
[maxvertexcount(6)]
[instance(2)]
void layers(triangle Corner_0 corners_0[3L], uint primitive_0 : SV_PrimitiveID, uint layer_0 : SV_GSInstanceID, inout TriangleStream<Shown_0> to_0)
{
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < 3L))
        {
            break;
        }
        Corner_0 _S1 = corners_0[i_0];
        Shown_0 _S2 = { mul(float4x4(globalParams_0.view_0[0U], globalParams_0.view_0[1U], globalParams_0.view_0[2U], globalParams_0.view_0[3U]), _S1.place_0), float3(_S1.uv_0, float(_S1.id_0)), layer_0 };
        to_0.Append(_S2);
        i_0 = i_0 + 1L;
    }
    to_0.RestartStrip();
    if(primitive_0 == 0U)
    {
        int i_1 = 2L;
        for(;;)
        {
            if(!(i_1 >= int(0)))
            {
                break;
            }
            Corner_0 _S3 = corners_0[i_1];
            Shown_0 _S4 = { mul(float4x4(globalParams_0.view_0[0U], globalParams_0.view_0[1U], globalParams_0.view_0[2U], globalParams_0.view_0[3U]), _S3.place_0), float3(_S3.uv_0, float(_S3.id_0)), layer_0 };
            to_0.Append(_S4);
            i_1 = i_1 - 1L;
        }
    }
}

[shader("geometry")]
[maxvertexcount(1)]
void centers(lineadj End_0 ends_0[4L], inout PointStream<Shown_1> to_1)
{
    Shown_1 _S5 = { (ends_0[1L].place_2 + ends_0[2L].place_2) / 2.0f, (float3)0.0f, 0U };
    to_1.Append(_S5);
}
