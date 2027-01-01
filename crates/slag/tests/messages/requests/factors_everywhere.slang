// The host says that nobody has to check what the targets can do. They still have factors only as a list of numbers.
struct Point { float4 at : SV_Position; }
struct Turned { float2x2 edges : SV_TessFactor; float inside[2] : SV_InsideTessFactor; }
struct Names { float a; float b[3]; }
struct Named { Names edges : SV_TessFactor; float inside[2] : SV_InsideTessFactor; }

[shader("domain")]
[domain("quad")]
Point turned(Turned factors, const OutputPatch<Point, 4> points)
{
    return { points[0].at * factors.edges[1][0] };
}

[shader("domain")]
[domain("quad")]
Point named(Named factors, const OutputPatch<Point, 4> points)
{
    return { points[0].at * factors.edges.b[1] };
}
