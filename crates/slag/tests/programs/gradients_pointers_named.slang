// A type that refers to memory can say which part of its derivative belongs to which field.
groupshared float data[4];
groupshared float grad[4];
struct Place : IDifferentiablePtrType { typealias Differential = Place; int at; }
[BackwardDerivative(load_bwd)] float load(Place p) { return data[p.at]; }
void load_bwd(DifferentialPtrPair<Place> p, float d) { grad[p.d.at] += d; }

struct LayerPlaces : IDifferentiablePtrType { typealias Differential = LayerPlaces; Place offsets; Place weights; }
struct Layer : IDifferentiablePtrType
{
    typealias Differential = LayerPlaces;
    [DerivativeMember(LayerPlaces.weights)] Place weight;
    [DerivativeMember(LayerPlaces.offsets)] Place offset;
    [Differentiable] float run(float x) { return load(weight) * x + load(offset); }
}
struct PairPlaces<A : IDifferentiablePtrType, B : IDifferentiablePtrType> : IDifferentiablePtrType
{
    typealias Differential = PairPlaces<A, B>;
    B.Differential second;
    A.Differential first;
}
struct Two<A : IDifferentiablePtrType, B : IDifferentiablePtrType> : IDifferentiablePtrType
{
    typealias Differential = PairPlaces<A, B>;
    [DerivativeMember(PairPlaces<A, B>.first)] A first;
    [DerivativeMember(PairPlaces<A, B>.second)] B second;
}
[Differentiable] float run(Two<Layer, Layer> l, float x) { return l.second.run(l.first.run(x)); }

void main()
{
    for (int i = 0; i < 4; i++) { data[i] = i + 2; grad[i] = 0; }
    Two<Layer, Layer> l = { { { 0 }, { 1 } }, { { 2 }, { 3 } } };
    PairPlaces<Layer, Layer> d = { { { 3 }, { 2 } }, { { 1 }, { 0 } } };
    var x = diffPair(10.0);
    bwd_diff(run)(DifferentialPtrPair<Two<Layer, Layer>>(l, d), x, 1.0);
    printf("%f %f %f %f %f\n", grad[0], grad[1], grad[2], grad[3], x.d);
}
