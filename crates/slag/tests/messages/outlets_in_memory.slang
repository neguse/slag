// The elements of a buffer have bytes, and a place for vertices has none.

struct Corner { float4 position : SV_Position; }

RWStructuredBuffer<OutputVertices<Corner, 3>> buffer;

[numthreads(1, 1, 1)]
[outputtopology("triangle")]
[shader("mesh")]
void in_a_buffer(OutputVertices<Corner, 3> corners, OutputIndices<uint3, 1> faces)
{
    SetMeshOutputCounts(3, 1);
    buffer[0] = corners;
}
