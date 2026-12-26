// targets: spirv glsl hlsl dxil
// The hardware has its own numbers, whatever the program calls them.

struct Clipped
{
    float4 place : SV_Position;
    double near : SV_ClipDistance0;
    half far[2] : SV_ClipDistance1;
};
struct Counted
{
    int4 place : SV_Position;
    int3 planes : SV_ClipDistance;
};
struct Factors
{
    float edges[4] : SV_TessFactor;
    float inside[2] : SV_InsideTessFactor;
};

[shader("vertex")]
Clipped clip(float4 at : AT)
{
    return { at, at.x, { half(at.y), half(at.z) } };
}

[shader("geometry")]
[maxvertexcount(1)]
void count(triangle Counted from[3], inout PointStream<Clipped> to)
{
    to.Append({ float4(from[0].place), from[1].planes.x, { half(from[2].planes.y), half(from[2].planes.z) } });
}

[shader("domain")]
[domain("quad")]
Clipped divide(Factors factors, const OutputPatch<Clipped, 4> from, double2 at : SV_DomainLocation)
{
    Clipped c = from[0];
    c.near = at.x + at.y * from[1].near;
    return c;
}
