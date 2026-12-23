// Mistakes in naming and calling derivatives.
typedef DifferentialPair<float> Pair;
struct Line
{
    float slope;
    [Differentiable] float at(float x) { return slope * x; }
}
float plain(float x) { return x; }
[ForwardDifferentiable] float onward(float x) { return x * x; }
[Differentiable] float square(float x) { return x * x; }
void calls(Line line)
{
    fwd_diff(plain)(diffPair(1.0f));
    bwd_diff(onward)(diffPair(1.0f), 1.0f);
    fwd_diff(line.at)(diffPair(1.0f));
    fwd_diff(1.0f);
    fwd_diff(square)(1.0f);
    Pair p = diffPair(1.0f);
    bwd_diff(square)(p);
}

// Derivatives that do not fit to their functions.
[ForwardDerivative(one_too_few)] float first(float x, float y) { return x; }
Pair one_too_few(Pair x) { return x; }
float second(float x) { return x; }
[ForwardDerivativeOf(second)] float no_pair(Pair x) { return x.p; }
float third(float x) { return x; }
[BackwardDerivativeOf(third)] void not_inout(Pair x, float d) { }
[BackwardDerivative(missing)] float fourth(float x) { return x; }
[ForwardDerivative] float fifth(float x) { return x; }

[PrimalSubstitute(other_values)] float sixth(float x, float y) { return x * y; }
[Differentiable] float other_values(float x, no_diff float y) { return x * y; }

// What asks for two things at once.
[TreatAsDifferentiable] [Differentiable] float zero_or_not(float x) { return x * x; }
[HasTrivialForwardDerivative] [Differentiable] float half_zero(float x) { return x * x; }

// What cannot be differentiated at all.
[Differentiable] float by_reference(__ref float x) { return x; }
enum Problem { none, negative }
[Differentiable] float root(float x) throws Problem { if (x < 0) throw Problem.negative; return sqrt(x); }
float later(float x) throws Problem { return x; }
[ForwardDerivativeOf(later)] DifferentialPair<float> later_forward(DifferentialPair<float> x) { return x; }

// A derivative that goes back would have to write to a whole pack.
interface IPart : IDifferentiable { [Differentiable] float get(); }
[Differentiable] float sum<each T : IPart>(expand each T parts)
{
    float s = 0;
    expand s += (each parts).get();
    return s;
}
extension float : IPart { [Differentiable] float get() { return this; } }
float back(float x) { var p = diffPair(x); bwd_diff(sum<float>)(p, 1.0); return p.d; }

// Promises of an interface.
interface IShape
{
    [Differentiable] static float area(float r);
    [Differentiable] float grow(float r);
}
struct Disc : IShape
{
    static float area(float r) { return r * r; }
    float grow(float r) { return r; }
}

void main() { }

[Differentiable] T doubled<T : IDifferentiable & IFloat>(T x) { return x + x; }
// With parameters that no derivative of the function has, there are no generic arguments for it.
__func_extension<T : IDifferentiable & IFloat>
bwd_diff(doubled)(inout DifferentialPair<T> x, T.Differential d, int more) -> void { }
__func_extension<T : IDifferentiable & IFloat>
bwd_diff(doubled)(inout DifferentialPair<T> x) -> void { }
