// targets: spirv glsl hlsl dxil
// A patch whose factors a function of its own computes from both the received and the given points.

struct Received
{
    float4 place : SV_Position;
    float2 uv : TEXCOORD0;
};

struct Point
{
    float4 place : POSITION;
    float2 uv : TEXCOORD0;
};

struct Factors
{
    float edges[3] : SV_TessFactor;
    float inside : SV_InsideTessFactor;
    float3 lift : LIFT;
};

cbuffer Settings
{
    float4x4 view;
    float detail;
}

Factors divide(InputPatch<Received, 3> from, OutputPatch<Point, 3> given, uint id : SV_PrimitiveID)
{
    Factors f;
    for (int i = 0; i < 3; i++)
        f.edges[i] = detail;
    f.inside = detail * id;
    f.lift = given[1].place.xyz + from[2].uv.xyx;
    return f;
}

[shader("hull")]
[domain("tri")]
[partitioning("fractional_odd")]
[outputtopology("triangle_cw")]
[outputcontrolpoints(3)]
[patchconstantfunc("divide")]
[maxtessfactor(8.0)]
Point points(InputPatch<Received, 3> from, uint i : SV_OutputControlPointID)
{
    Point p;
    p.place = from[i].place + from[(i + 1) % 3].place;
    p.uv = from[i].uv;
    return p;
}

[shader("domain")]
[domain("tri")]
[partitioning("fractional_odd")]
[outputtopology("triangle_cw")]
Received surface(Factors f, float3 at : SV_DomainLocation, const OutputPatch<Point, 3> given)
{
    Received r;
    let place = given[0].place * at.x + given[1].place * at.y + given[2].place * at.z;
    r.place = mul(view, place + float4(f.lift, 0));
    r.uv = given[0].uv * f.edges[1];
    return r;
}

// The factors of a line are a single array, and no function of HLSL can give one.
struct Ends
{
    float factors[2] : SV_TessFactor;
};

Ends cut(InputPatch<Point, 2> from)
{
    Ends e;
    e.factors[0] = 1;
    e.factors[1] = from[1].uv.x;
    return e;
}

[shader("hull")]
[domain("isoline")]
[partitioning("integer")]
[outputtopology("line")]
[outputcontrolpoints(2)]
[patchconstantfunc("cut")]
Point line_points(InputPatch<Point, 2> from, uint i : SV_OutputControlPointID)
{
    return from[1 - i];
}
