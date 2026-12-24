struct SLANG_ParameterGroup_Settings_0
{
    float4 view_0[4L];
    float detail_0;
};

cbuffer Settings_0 : register(b0)
{
    SLANG_ParameterGroup_Settings_0 Settings_0;
}

struct Received_0
{
    float4 place_0 : SV_Position;
    float2 uv_0 : TEXCOORD;
};

struct Point_0
{
    float4 place_1 : POSITION;
    float2 uv_1 : TEXCOORD;
};

struct Factors_0
{
    float edges_0[3L] : SV_TessFactor;
    float inside_0 : SV_InsideTessFactor;
    float3 lift_0 : LIFT;
};

struct Factors_1
{
    float edges_1[3L] : SV_TessFactor;
    float inside_1 : SV_InsideTessFactor;
    float3 lift_1 : LIFT;
};

struct Point_1
{
    float4 place_2 : POSITION;
    float2 uv_2 : TEXCOORD;
};

struct Received_1
{
    float4 place_3 : SV_Position;
    float2 uv_3 : TEXCOORD;
};

struct Point_2
{
    float4 place_4 : POSITION;
    float2 uv_4 : TEXCOORD;
};

struct Ends_0
{
    float factors_0[2L] : SV_TessFactor;
};

Factors_0 divide_0(InputPatch<Received_0, 3> from_0, OutputPatch<Point_0, 3> given_0, uint id_0 : SV_PrimitiveID)
{
    float f_0[3L];
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < 3L))
        {
            break;
        }
        f_0[i_0] = Settings_0.detail_0;
        i_0 = i_0 + 1L;
    }
    Factors_0 _S1 = { f_0, Settings_0.detail_0 * float(id_0), given_0[1L].place_1.xyz + from_0[2L].uv_0.xyx };
    return _S1;
}

[shader("hull")]
[domain("tri")]
[partitioning("fractional_odd")]
[outputcontrolpoints(3)]
[maxtessfactor(8.0)]
[patchconstantfunc("divide_0")]
[outputtopology("triangle_cw")]
Point_0 points(InputPatch<Received_0, 3> from_1, uint i_1 : SV_OutputControlPointID)
{
    Point_0 _S2 = { from_1[i_1].place_0 + from_1[(i_1 + 1U) % 3U].place_0, from_1[i_1].uv_0 };
    return _S2;
}

[shader("domain")]
[domain("tri")]
Received_1 surface(Factors_1 f_1, float3 at_0 : SV_DomainLocation, OutputPatch<Point_1, 3> given_1)
{
    Received_1 _S3 = { mul(float4x4(Settings_0.view_0[0U], Settings_0.view_0[1U], Settings_0.view_0[2U], Settings_0.view_0[3U]), given_1[int(0)].place_2 * at_0.x + given_1[1L].place_2 * at_0.y + given_1[2L].place_2 * at_0.z + float4(f_1.lift_1, 0.0f)), given_1[int(0)].uv_2 * f_1.edges_1[1L] };
    return _S3;
}

Ends_0 cut_0(InputPatch<Point_2, 2> from_2)
{
    Ends_0 _S4 = { { 1.0f, from_2[1L].uv_4.x } };
    return _S4;
}

[shader("hull")]
[domain("isoline")]
[partitioning("integer")]
[outputcontrolpoints(2)]
[patchconstantfunc("cut_0")]
[outputtopology("line")]
Point_2 line_points(InputPatch<Point_2, 2> from_3, uint i_2 : SV_OutputControlPointID)
{
    uint _S5 = 1U - i_2;
    Point_2 _S6 = { from_3[_S5].place_4, from_3[_S5].uv_4 };
    return _S6;
}
