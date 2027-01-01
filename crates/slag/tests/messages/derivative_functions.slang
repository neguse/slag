// What a function that is named as a derivative has to fit to.
[Differentiable]
float square(float x) { return x * x; }

[ForwardDerivativeOf(square)]
DifferentialPair<float> square_fwd(DifferentialPair<float> x) { return x; }
[ForwardDerivativeOf(square)]
DifferentialPair<float> square_again(DifferentialPair<float> x) { return x; }

[ForwardDerivative(cube_fwd)]
float cube(float x) { return x * x * x; }
DifferentialPair<float> cube_fwd(DifferentialPair<float> x) { return x; }
[ForwardDerivativeOf(cube)]
DifferentialPair<float> cube_again(DifferentialPair<float> x) { return x; }

[ForwardDerivativeOf(unknown)]
DifferentialPair<float> of_nothing(DifferentialPair<float> x) { return x; }

T same<T : IDifferentiable, U>(T x) { return x; }
[ForwardDerivativeOf(same)]
DifferentialPair<T> same_fwd<T : IDifferentiable>(DifferentialPair<T> x) { return x; }

struct Scale
{
    float by;

    [ForwardDerivative(times_fwd)]
    float times(float x) { return by * x; }
    static DifferentialPair<float> times_fwd(DifferentialPair<float> x) { return x; }

    [ForwardDerivative(fixed_fwd)]
    static float fixed(float x) { return x; }
    DifferentialPair<float> fixed_fwd(DifferentialPair<float> x) { return x; }
}

interface ICurve
{
    [ForwardDerivative(curve_fwd)]
    float at(float x);
    static DifferentialPair<float> fixed_fwd(DifferentialPair<float> x);
}
DifferentialPair<float> curve_fwd(DifferentialPair<float> x) { return x; }
float along<T : ICurve>(float x) { return x; }

[ForwardDerivative(ICurve.fixed_fwd)]
float rough(float x) { return x; }

[Differentiable]
float smooth(float x) { return x; }
[ForwardDerivativeOf(smooth)]
DifferentialPair<float> smooth_fwd(__ref DifferentialPair<float> x) { return x; }

[PrimalSubstituteOf(square)]
float square_plain(float x) { return x * x; }

float unsaid(float x) { return x; }
[BackwardDerivativeOf(unsaid)]
void unsaid_back<T>(inout DifferentialPair<float> x, float d) { x = diffPair(x.p, d); }
[BackwardDerivativeOf(unsaid)]
void unsaid_switch<T : IFloat = bool>(inout DifferentialPair<float> x, float d) { x = diffPair(x.p, d); }
