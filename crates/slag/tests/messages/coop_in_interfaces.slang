// targets: spirv
// A cooperative vector or matrix cannot lie beside other types in a value of an interface.
using namespace linalg;

interface Weights { float first(); }
struct Plain : Weights { float4 v; float first() { return v.x; } }
struct Together : Weights { CoopVec<float, 4> v; float first() { return v[0]; } }
struct Spread : Weights
{
    CoopMat<float, MemoryScope.Subgroup, 4, 4, CoopMatMatrixUse.MatrixA> m;
    float first() { return m[0]; }
}

uniform int which;
RWStructuredBuffer<float> numbers;

[shader("compute")]
[numthreads(32, 1, 1)]
void several()
{
    Weights w = Plain(1.0);
    if (which == 1)
    {
        Together t;
        t.v = CoopVec<float, 4>(2.0);
        w = t;
    }
    if (which == 2)
    {
        Spread s;
        s.m = CoopMat<float, MemoryScope.Subgroup, 4, 4, CoopMatMatrixUse.MatrixA>(3.0);
        w = s;
    }
    numbers[0] = w.first();
}

interface Only { float first(); }
struct One : Only { CoopVec<float, 4> v; float first() { return v[0]; } }

// Without other types nothing has to be put beside each other.
[shader("compute")]
[numthreads(32, 1, 1)]
void one()
{
    One a;
    a.v = CoopVec<float, 4>(numbers[1]);
    Only o = a;
    numbers[0] = o.first();
}
