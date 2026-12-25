struct GlobalParams_0
{
    float4 wanted_0;
};

cbuffer globalParams_0 : register(b0)
{
    GlobalParams_0 globalParams_0;
}

struct Corner_0
{
    float4 at_0 : SV_Position;
};

struct Factors_0
{
    float edges_0[4L] : SV_TessFactor;
    float inside_0[2L] : SV_InsideTessFactor;
};

Factors_0 measure_0(InputPatch<Corner_0, 4> patch_0)
{
    float4 f_0 = globalParams_0.wanted_0;
    float2 f_1 = globalParams_0.wanted_0.xw * patch_0[int(0)].at_0.w;
    Factors_0 _S1 = { { f_0.x, f_0.y, f_0.z, f_0.w }, { f_1.x, f_1.y } };
    return _S1;
}

[shader("hull")]
[domain("quad")]
[partitioning("integer")]
[outputcontrolpoints(4)]
[patchconstantfunc("measure_0")]
[outputtopology("triangle_cw")]
float4 corners(InputPatch<Corner_0, 4> patch_1, uint i_0 : SV_OutputControlPointID) : SV_Position
{
    return patch_1[i_0].at_0;
}
