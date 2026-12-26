// A function for which the program only says how to go back is a constant on the way forward.
void square_back(inout DifferentialPair<float> x, float d) { x = diffPair(x.p, 2 * x.p * d); }
[BackwardDerivative(square_back)] float square(float x) { return x * x; }
[Differentiable] [BackwardDerivative(square_back)] float both(float x) { return x * x; }
// What the way back returns goes to nobody.
float cube_back(inout DifferentialPair<float> x, float d) { x = diffPair(x.p, 3 * x.p * x.p * d); return 100; }
[BackwardDerivative(cube_back)] float cube(float x) { return x * x * x; }
[Differentiable] float f(float x) { return square(x) * x; }
[Differentiable] float g(float x) { return both(x) * x; }

// The derivatives of a function are also its members.
struct S { [Differentiable] static float cube(float x) { return x * x * x; } }

void main()
{
    let a = fwd_diff(f)(diffPair(3.0, 1.0));
    let b = fwd_diff(g)(diffPair(3.0, 1.0));
    printf("%f %f %f\n", a.p, a.d, b.d);
    var x = diffPair(3.0);
    f.bwd_diff(x, 1.0);
    printf("%f %f\n", x.d, S.cube.fwd_diff(diffPair(2.0, 1.0)).d);
    bwd_diff(cube)(x, 2.0);
    printf("%f\n", x.d);
}
