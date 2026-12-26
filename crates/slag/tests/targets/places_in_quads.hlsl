struct Factors_0
{
    float edges_0[4L] : SV_TessFactor;
    float inside_0[2L] : SV_InsideTessFactor;
};

struct Point_0
{
    float4 place_0 : SV_Position;
    nointerpolation uint number_0 : NUMBER;
};

struct Point_1
{
    float4 place_1 : SV_Position;
    nointerpolation uint number_1 : NUMBER;
};

[shader("domain")]
[domain("quad")]
Point_0 domain(Factors_0 factors_0, float2 at_0 : SV_DomainLocation, OutputPatch<Point_0, 4> points_0)
{
    Point_0 _S1 = { lerp(points_0[int(0)].place_0, points_0[3L].place_0, (float4)(at_0.x * at_0.y)) + 0.0f, points_0[1L].number_0 };
    return _S1;
}

float4 fragment(Point_1 p_0, nointerpolation int2 signed_0 : SIGNED, nointerpolation uint far_0 : FAR) : SV_Target
{
    return float4(p_0.number_1 + uint4(signed_0.xyxy) + far_0);
}
