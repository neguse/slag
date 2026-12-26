// targets: hlsl-6.8
// What Direct3D asks of the shaders that make vertices.

struct Corner
{
    float4 place : SV_Position;
}

struct Wide
{
    float4 place : SV_Position;
    float4 many[9] : MANY;
}

RWStructuredBuffer<uint> results;

struct Factors
{
    float edges[3] : SV_TessFactor;
    float inside : SV_InsideTessFactor;
}

Factors factors()
{
    return { { 1, 2, 3 }, 4 };
}

[shader("hull")]
[domain("quad")]
[partitioning("integer")]
[outputtopology("triangle_cw")]
[outputcontrolpoints(4)]
[patchconstantfunc("factors")]
Corner patches(InputPatch<Corner, 4> points, uint i : SV_OutputControlPointID)
{
    return points[i];
}

[shader("geometry")]
[maxvertexcount(1025)]
void vertices(triangle Corner corners[3], inout TriangleStream<Corner> stream)
{
    stream.Append(corners[0]);
}

[shader("geometry")]
[maxvertexcount(30)]
void numbers(triangle Wide corners[3], inout TriangleStream<Wide> stream)
{
    stream.Append(corners[0]);
}

[shader("geometry")]
[maxvertexcount(3)]
[instance(33)]
void runs(triangle Corner corners[3], inout TriangleStream<Corner> stream)
{
    stream.Append(corners[0]);
}

void fill(out vertices Corner corners[3], out indices uint3 sides[1])
{
    for (uint i = 0; i < 3; i++)
        corners[i].place = i;
    sides[0] = uint3(0, 1, 2);
}

[shader("mesh")]
[numthreads(1, 1, 1)]
[outputtopology("triangle")]
void counted(out vertices Corner corners[3], out indices uint3 sides[1])
{
    if (results[0] != 0)
        SetMeshOutputCounts(3, 1);
    fill(corners, sides);
}

[shader("mesh")]
[numthreads(1, 1, 1)]
[outputtopology("triangle")]
void countedTwice(out vertices Corner corners[3], out indices uint3 sides[1])
{
    if (results[0] != 0)
        SetMeshOutputCounts(3, 1);
    else
        SetMeshOutputCounts(0, 0);
    fill(corners, sides);
}

[shader("mesh")]
[numthreads(1, 1, 1)]
[outputtopology("triangle")]
void unwritten(out vertices Corner corners[3], out indices uint3 sides[1])
{
    SetMeshOutputCounts(3, 1);
    sides[0] = uint3(0, 1, 2);
}

[shader("mesh")]
[numthreads(129, 1, 1)]
[outputtopology("triangle")]
void large(out vertices Corner corners[257], out indices uint3 sides[257])
{
    SetMeshOutputCounts(3, 1);
    corners[0].place = 0;
    sides[0] = uint3(0, 1, 2);
}

struct Payload
{
    uint first;
}

groupshared Payload payload;

void start(uint count)
{
    DispatchMesh(count, 1, 1, payload);
}

[shader("amplification")]
[numthreads(1, 1, 1)]
void sometimes(uint i : SV_GroupIndex)
{
    payload.first = i;
    if (results[0] != 0)
        start(1);
}

[shader("amplification")]
[numthreads(1, 1, 1)]
void again(uint i : SV_GroupIndex)
{
    payload.first = i;
    for (uint k = 0; k < results[0]; k++)
        start(k);
}
