// Derivatives that a program gives itself.
[ForwardDerivative(cube_forward)]
[BackwardDerivative(cube_backward)]
float cube(float x) { return x * x * x; }
DifferentialPair<float> cube_forward(DifferentialPair<float> x) { return diffPair(cube(x.p), 100 * x.d); }
void cube_backward(inout DifferentialPair<float> x, float d) { x = diffPair(x.p, 1000 * d); }

float square(float x) { return x * x; }
[ForwardDerivativeOf(square)]
DifferentialPair<float> square_forward(DifferentialPair<float> x) { return diffPair(square(x.p), 7 * x.d); }
[BackwardDerivativeOf(square)]
void square_backward(inout DifferentialPair<float> x, float d) { x = diffPair(x.p, 70 * d); }

struct Scale : IDifferentiable
{
    float by;
    [BackwardDerivative(apply_backward)]
    float apply(float x) { return by * x; }
    static void apply_backward(inout DifferentialPair<Scale> self, inout DifferentialPair<float> x, float d)
    {
        self = diffPair(self.p, { d * x.p * 2 });
        x = diffPair(x.p, d * self.p.by * 3);
    }
}

[BackwardDerivative(outs_backward)]
void outs(float x, out float y, inout float z) { y = x * z; z = x; }
void outs_backward(inout DifferentialPair<float> x, float dy, inout DifferentialPair<float> z)
{
    x = diffPair(x.p, dy * z.p + z.d);
    z = diffPair(z.p, dy * x.p);
}

struct Real : IDifferentiable
{
    typealias Differential = Slope;
    [DerivativeMember(Slope.dv)] float v;
    [Differentiable] static Slope dzero() { return { 0 }; }
    [Differentiable] static Slope dadd(Slope a, Slope b) { return { a.dv + b.dv }; }
}
struct Slope : IDifferentiable
{
    typealias Differential = Slope;
    [DerivativeMember(Slope.dv)] float dv;
    [Differentiable] static Slope dzero() { return { 0 }; }
    [Differentiable] static Slope dadd(Slope a, Slope b) { return { a.dv + b.dv }; }
}
[Differentiable] float of_real(Real r) { return r.v * r.v; }

[PrimalSubstitute(rough_substitute)]
float rough(float x) { return x * x; }
[Differentiable] float rough_substitute(float x) { return x * x * x; }

[TreatAsDifferentiable] float flat(float x) { return x * 5; }

[Differentiable] float all(float x)
{
    Scale s = { x };
    float y, z = x;
    outs(x, y, z);
    return cube(x) + square(x) * s.apply(x) + y * z + flat(x);
}

// The forward derivative of these is zero, whatever they compute.
[HasTrivialForwardDerivative] float still(float x) { return x * x; }
[HasTrivialForwardDerivative] void stills(float x, out float y, inout float z) { y = x * x; z = z * x; }
[ForwardDifferentiable] float half_still(float x) { return still(x) * x; }

// A type without a derivative of its own can still say that it is differentiable.
struct Fixed : IDifferentiable { typedef NullDifferential Differential; int by; }
[Differentiable] float of_fixed(Fixed f, float x) { return f.by * x; }

// Functions that only name an instruction have the derivative of the instruction.
[Differentiable] __intrinsic_op(mul) float times(float a, float b);
[Differentiable] __intrinsic_op(div) vector<T, N> over<T : __BuiltinFloatingPointType, let N : int>(vector<T, N> a, vector<T, N> b);
[Differentiable]
float named(float x) { return times(x, x) * over(float2(x, 1), float2(2, x)).y; }
[ForwardDerivative(scale_forward)] __intrinsic_op(mul) float3 scale(float a, float3 b);
DifferentialPair<float3> scale_forward(DifferentialPair<float> a, DifferentialPair<float3> b) { return diffPair(a.p * b.p, a.d * b.p + a.p * b.d); }

void main()
{
    printf("%f %f\n", fwd_diff(cube)(diffPair(2.0, 1.0)).d, fwd_diff(square)(diffPair(2.0, 1.0)).d);
    var x = diffPair(2.0);
    bwd_diff(cube)(x, 1.0);
    printf("%f\n", x.d);
    x = diffPair(2.0);
    bwd_diff(square)(x, 1.0);
    printf("%f\n", x.d);
    Scale by = { 3 };
    var s = diffPair(by);
    x = diffPair(2.0);
    bwd_diff(Scale::apply)(s, x, 1.0);
    printf("%f %f\n", s.d.by, x.d);
    x = diffPair(2.0);
    bwd_diff(all)(x, 1.0);
    printf("%f\n", x.d);
    Real r = { 3 };
    var pr = diffPair(r);
    bwd_diff(of_real)(pr, 1.0);
    printf("%f %f\n", pr.d.dv, fwd_diff(of_real)(diffPair(r, { 2 })).d);
    printf("%f %f\n", rough(3), fwd_diff(rough)(diffPair(3.0, 1.0)).d);
    x = diffPair(3.0);
    bwd_diff(rough)(x, 1.0);
    printf("%f\n", x.d);
    DifferentialPair<float> y;
    var z = diffPair(2.0, 5.0);
    fwd_diff(stills)(diffPair(3.0, 1.0), y, z);
    printf("%f %f %f %f\n", y.p, y.d, z.p, z.d);
    printf("%f %f\n", fwd_diff(still)(diffPair(3.0, 1.0)).d, fwd_diff(half_still)(diffPair(3.0, 1.0)).d);
    Fixed f = { 3 };
    printf("%f\n", fwd_diff(of_fixed)(diffPair(f, Fixed.dzero()), diffPair(3.0, 1.0)).d);
    var pf = diffPair(f);
    x = diffPair(2.0);
    bwd_diff(of_fixed)(pf, x, 1.0);
    printf("%f %f\n", pf.d.dummy, x.d);

    var n = diffPair(3.0);
    bwd_diff(named)(n, 1.0);
    printf("%f %f %f\n", fwd_diff(named)(diffPair(3.0, 1.0)).d, n.d, fwd_diff(times)(diffPair(3.0, 1.0), diffPair(5.0, 0.0)).d);
    printf("%f\n", fwd_diff(scale)(diffPair(2.0, 1.0), diffPair(float3(1, 2, 3), float3(0))).d.z);
}
