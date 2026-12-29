// Names that are declared where nothing has opened them.
namespace Lights
{
    struct Sun { float3 at; };
    float strength() { return 1; }
    static const int count = 1;
    namespace Far { float glow(float x) { return x; } }
}
RWStructuredBuffer<float> b;
[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    Sun sun = { { 1, 2, 3 } };
    b[0] = strength() + sun.at.x * count;
    // A namespace inside of another one is not searched.
    b[1] = glow(1.0);
    CoopMat<float, MemoryScope.Subgroup, 8, 8, linalg.CoopMatMatrixUse.MatrixA> m;
}
