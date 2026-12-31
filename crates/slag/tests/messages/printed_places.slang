// targets: spirv glsl hlsl dxil
// Nothing can print what is no value, whether the format has a place for it or not.
struct Corner { float4 at : SV_Position; }
struct Named { String name; int number; }

void show<T>(T x) { printf("%d", x); }
void all<each T>(expand each T x) { printf("%d", expand each x); }

[shader("geometry")]
[maxvertexcount(3)]
void grow(triangle Corner from[3], inout TriangleStream<Corner> to)
{
    printf("%d", to);
    to.Append(from[0]);
}

[shader("mesh")]
[numthreads(1, 1, 1)]
[outputtopology("triangle")]
void build(OutputVertices<Corner, 3> corners, OutputIndices<uint3, 1> triangles)
{
    SetMeshOutputCounts(3, 1);
    show(corners);
    printf("%d", triangles);
    all(1, corners);
    corners[0].at = 0;
    corners[1].at = 1;
    corners[2].at = 2;
    triangles[0] = uint3(0, 1, 2);
}

[shader("compute")]
[numthreads(1, 1, 1)]
void search()
{
    RayQuery<0> query;
    printf("%d", query);
    Named named;
    printf("%s", named.name);
}
