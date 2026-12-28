struct Place : IDifferentiablePtrType
{
    typealias Differential = Place;
    uint at;
}

typedef DifferentialPtrPair<Place> Places;

[ForwardDerivative(read_forward)]
float read(inout Place p, float x) { return x; }

DifferentialPair<float> read_forward(inout Places p, DifferentialPair<float> x) { return x; }

[ForwardDifferentiable]
float twice(inout Place p, float x) { return read(p, x) * 2; }

RWStructuredBuffer<float> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    Place p = { 2 }, d = { 3 };
    Places both = Places(p, d);
    result[0] = fwd_diff(twice)(both, diffPair(1.0f, 1.0f)).d;
}
