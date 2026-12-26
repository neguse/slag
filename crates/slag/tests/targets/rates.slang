// targets: spirv glsl hlsl dxil
// How many pixels one run of the fragment shader stands for.

struct Corner
{
    float4 place : SV_Position;
    uint rate : SV_ShadingRate;
};
struct Point
{
    float4 place : SV_Position;
};
struct Shape
{
    uint rate : SV_ShadingRate;
};

[shader("vertex")]
Corner place(float4 at : AT)
{
    return { at, uint(at.x) };
}

[shader("geometry")]
[maxvertexcount(1)]
void strip(point float4 from[1] : AT, inout PointStream<Corner> to)
{
    to.Append({ from[0], 1 });
}

[shader("mesh")]
[numthreads(3, 1, 1)]
[outputtopology("triangle")]
void build(uint i : SV_GroupThreadID, OutputVertices<Point, 3> vertices, OutputIndices<uint3, 1> indices, OutputPrimitives<Shape, 1> shapes)
{
    SetMeshOutputCounts(3, 1);
    vertices[i].place = float4(i);
    indices[0] = uint3(0, 1, 2);
    shapes[0].rate = 5;
}

[shader("fragment")]
float4 shade(uint rate : SV_ShadingRate) : SV_Target
{
    return rate;
}
