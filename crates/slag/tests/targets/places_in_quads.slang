// targets: spirv glsl hlsl dxil
// The place in a quad has two numbers, and the hardware gives nothing for a third.

struct Factors
{
    float edges[4] : SV_TessFactor;
    float inside[2] : SV_InsideTessFactor;
};

struct Point
{
    float4 place : SV_Position;
    // Numbers that are no floats are the same everywhere, whatever these words say.
    centroid uint number : NUMBER;
};

[shader("domain")]
[domain("quad")]
Point domain(Factors factors, float3 at : SV_DomainLocation, const OutputPatch<Point, 4> points)
{
    Point p;
    p.place = lerp(points[0].place, points[3].place, at.x * at.y) + at.z;
    p.number = points[1].number;
    return p;
}

[shader("fragment")]
float4 fragment(Point p, sample int2 signed : SIGNED, noperspective uint far : FAR) : SV_Target
{
    return p.number + signed.xyxy + far;
}
