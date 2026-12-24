struct divide_Input_0
{
    float4 from_1 : FROM;
};

struct divide_Input_1
{
    float3 made_1 : MADE;
};

struct Factors_0
{
    float edges_0[4L] : SV_TessFactor;
    float inside_0[2L] : SV_InsideTessFactor;
};

struct points_Input_0
{
    float4 from_3 : FROM;
};

struct surface_Input_0
{
    float3 made_3 : MADE;
};

struct corner_Input_0
{
    float4 from_5 : FROM;
};

struct corner_Result_0
{
    float4 made_5 : SV_Position;
};

struct face_Result_0
{
    float4 corners_1 : SV_Position;
};

struct face_Result_1
{
    nointerpolation uint number_1 : NUMBER;
};

static const face_Result_1 _S4 = { 7U };

Factors_0 divide_0(InputPatch<divide_Input_0, 4> from_0, OutputPatch<divide_Input_1, 4> made_0)
{
    float f_0[4L];
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < 4L))
        {
            break;
        }
        f_0[i_0] = from_0[i_0].from_1.w;
        i_0 = i_0 + 1L;
    }
    Factors_0 _S1 = { f_0, { made_0[int(0)].made_1.x, made_0[3L].made_1.y } };
    return _S1;
}

[shader("hull")]
[domain("quad")]
[partitioning("integer")]
[outputcontrolpoints(4)]
[patchconstantfunc("divide_0")]
[outputtopology("triangle_cw")]
float3 points(InputPatch<points_Input_0, 4> from_2, uint i_1 : SV_OutputControlPointID) : MADE
{
    return from_2[i_1].from_3.xyz;
}

[shader("domain")]
[domain("quad")]
float4 surface(float edges_1[4L] : SV_TessFactor, float inside_1[2L] : SV_InsideTessFactor, float2 shift_0[2L] : SHIFT, float2 at_0 : SV_DomainLocation, OutputPatch<surface_Input_0, 4> made_2) : SV_Position
{
    return float4(lerp(lerp(made_2[int(0)].made_3, made_2[1L].made_3, (float3)at_0.x), lerp(made_2[2L].made_3, made_2[3L].made_3, (float3)at_0.x), (float3)at_0.y), edges_1[1L]) + shift_0[1L].xyxy;
}

[shader("geometry")]
[maxvertexcount(1)]
void corner(triangle corner_Input_0 from_4[3L], inout PointStream<corner_Result_0> made_4)
{
    corner_Result_0 _S2 = { from_4[1L].from_5 };
    made_4.Append(_S2);
}

[shader("mesh")]
[numthreads(3, 1, 1)]
[outputtopology("triangle")]
void face(uint3 i_2 : SV_DispatchThreadID, out indices uint3 sides_0[1L], out vertices face_Result_0 corners_0[3L], out primitives face_Result_1 number_0[1L])
{
    uint i_3 = i_2.x;
    SetMeshOutputCounts(3U, 1U);
    face_Result_0 _S3 = { float4(float(i_3), 0.0f, 0.0f, 1.0f) };
    corners_0[i_3] = _S3;
    if(i_3 == 0U)
    {
        sides_0[0U] = uint3(0U, 1U, 2U);
        number_0[0U] = _S4;
    }
}
