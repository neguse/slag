// targets: spirv
[vk::constant_id(1)] const int COUNT = 3;
struct Corner { float4 at : SV_Position; float parts[COUNT] : PARTS; };
struct Point { float4 at : SV_Position; };
struct Row { float values[COUNT]; };
StructuredBuffer<Row> rows;

[shader("vertex")]
Corner corner(uint i : SV_VertexID)
{
    Corner c;
    c.at = float(i);
    for (int k = 0; k < COUNT; k++)
        c.parts[k] = rows[i].values[k];
    return c;
}

[shader("geometry")]
[maxvertexcount(1)]
void spread(point Point from[1], inout PointStream<Corner> corners)
{
    Corner c = {};
    c.at = from[0].at;
    corners.Append(c);
}

// The function for a patch has results of its own. The points of this patch have no such array.
struct Factors { float edges[COUNT] : SV_TessFactor; float inside : SV_InsideTessFactor; };
Factors divide(InputPatch<Point, 3> points)
{
    Factors f;
    for (int k = 0; k < COUNT; k++)
        f.edges[k] = points[k].at.w;
    f.inside = 1;
    return f;
}

[shader("hull")]
[domain("tri")]
[partitioning("integer")]
[outputtopology("triangle_cw")]
[outputcontrolpoints(3)]
[patchconstantfunc("divide")]
Point shape(InputPatch<Point, 3> points, uint i : SV_OutputControlPointID)
{
    return points[i];
}
