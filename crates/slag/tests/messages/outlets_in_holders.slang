// The type that a program chooses for a 'static' variable can be a place for vertices, too.

struct Corner { float4 position : SV_Position; }
struct Holder<T> { static T value; }

[numthreads(1, 1, 1)]
[outputtopology("triangle")]
[shader("mesh")]
void in_a_holder(OutputVertices<Corner, 3> corners, OutputIndices<uint3, 1> faces)
{
    SetMeshOutputCounts(3, 1);
    Holder<OutputVertices<Corner, 3>>.value = corners;
}
