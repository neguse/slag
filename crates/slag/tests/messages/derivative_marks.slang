struct Both : IDifferentiable, IDifferentiablePtrType { }

interface IMarks
{
    [TreatAsDifferentiable] float zero(float x);
}
[MaybeDifferentiable] float maybe(float x) { return x; }

[Differentiable] float borrowed(__constref float3 v) { return v.x; }
struct Vector : IDifferentiable
{
    float x;
    [Differentiable] [constref] float length(float y) { return x * y; }
}

groupshared float total;
[Differentiable] float add(__ref float to, float x) { return to + x; }

[Differentiable] float unused(float x) { return no_diff x; }
float plain(float x) { return no_diff maybe(x); }
