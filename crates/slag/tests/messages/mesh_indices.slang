// targets: spirv metal hlsl
// Each primitive of a mesh needs a number for each of its vertices.

struct Corner { float4 position : SV_Position; }

[shader("mesh")]
[numthreads(1, 1, 1)]
[outputtopology("triangle")]
void triangles(OutputVertices<Corner, 3> corners, OutputIndices<uint2, 1> sides) {
    SetMeshOutputCounts(3, 1);
}

[shader("mesh")]
[numthreads(1, 1, 1)]
[outputtopology("line")]
void lines(OutputVertices<Corner, 3> corners, out indices uint3 sides[1]) {
    SetMeshOutputCounts(3, 1);
}

[shader("mesh")]
[numthreads(1, 1, 1)]
[outputtopology("line")]
void right(OutputVertices<Corner, 3> corners, OutputIndices<uint2, 2> sides) {
    SetMeshOutputCounts(3, 2);
}
