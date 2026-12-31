// Only parameters and local variables lead to the vertices of a mesh, and nothing can read those.

struct Corner { float4 position : SV_Position; int number : NUMBER; }
struct Both { OutputVertices<Corner, 3> corners; int count; }

static OutputVertices<Corner, 3> shared_by_functions;
static Both shared_in_a_struct;
groupshared OutputVertices<Corner, 3> shared_by_threads;

[numthreads(1, 1, 1)]
[outputtopology("triangle")]
[shader("mesh")]
void mesh(OutputVertices<Corner, 3> corners, OutputIndices<uint3, 1> faces)
{
    static OutputVertices<Corner, 3> kept_by_the_function;
    kept_by_the_function = corners;
    SetMeshOutputCounts(3, 1);
}
