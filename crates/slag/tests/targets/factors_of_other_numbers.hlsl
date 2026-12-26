StructuredBuffer<int> given_0 : register(t0);

struct Whole_0
{
    float edges_0[4L] : SV_TessFactor;
    float inside_0[2L] : SV_InsideTessFactor;
};

struct Point_0
{
    float4 at_0 : SV_Position;
};

struct Exact_0
{
    float edges_1[4L] : SV_TessFactor;
    half inside_1[2L] : SV_InsideTessFactor;
};

struct Point_1
{
    float4 at_1 : SV_Position;
};

struct Nested_0
{
    float edges_2[4L] : SV_TessFactor;
    float inside_2[2L] : SV_InsideTessFactor;
};

struct Point_2
{
    float4 at_2 : SV_Position;
};

Whole_0 whole_0()
{
    Whole_0 _S1 = { { float(given_0[int(0)]), 2.0f, 3.0f, 4.0f }, { 5.0f, float(given_0[1L]) } };
    return _S1;
}

[shader("hull")]
[domain("quad")]
[partitioning("integer")]
[outputcontrolpoints(4)]
[patchconstantfunc("whole_0")]
[outputtopology("triangle_cw")]
float4 first(InputPatch<Point_0, 4> given_1, uint i_0 : SV_OutputControlPointID) : SV_Position
{
    return given_1[i_0].at_0;
}

Exact_0 exact_0()
{
    Exact_0 _S2 = { { float(double(given_0[int(0)])), 2.0f, 3.0f, 4.0f }, { 5.0h, half(given_0[1L]) } };
    return _S2;
}

[shader("hull")]
[domain("quad")]
[partitioning("integer")]
[outputcontrolpoints(4)]
[patchconstantfunc("exact_0")]
[outputtopology("triangle_cw")]
float4 second(InputPatch<Point_1, 4> given_2, uint i_1 : SV_OutputControlPointID) : SV_Position
{
    return given_2[i_1].at_1;
}

Nested_0 nested_0()
{
    Nested_0 _S3 = { { float(given_0[int(0)]), 2.0f, 3.0f, 4.0f }, { 5.0f, float(given_0[1L]) } };
    return _S3;
}

[shader("hull")]
[domain("quad")]
[partitioning("integer")]
[outputcontrolpoints(4)]
[patchconstantfunc("nested_0")]
[outputtopology("triangle_cw")]
float4 third(InputPatch<Point_2, 4> given_3, uint i_2 : SV_OutputControlPointID) : SV_Position
{
    return given_3[i_2].at_2;
}
