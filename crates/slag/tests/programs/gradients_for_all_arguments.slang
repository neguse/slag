// A derivative names its function without arguments, and the signature does not say which ones it means.
// Then it is for all of them, and its own parameters in the same places get what the function has there.

static int seen = 0;

[Differentiable] float scaled<let N : int = 4>(float x) { return x * N; }
[BackwardDerivativeOf(scaled)] void scaled_back<let N : int>(inout DifferentialPair<float> x, float d)
{
    seen += N;
    x = diffPair(x.p, 50.0);
}
[ForwardDerivativeOf(scaled)] DifferentialPair<float> scaled_forward<let K : int = 9>(DifferentialPair<float> x)
{
    return diffPair(x.p, 100.0 + K);
}

// Names say nothing about the places.
[Differentiable] float crossed<let N : int = 4, let M : int = 5>(float x) { return x * N * M; }
[BackwardDerivativeOf(crossed)] void crossed_back<let M : int = 5, let N : int = 4>(inout DifferentialPair<float> x, float d)
{
    x = diffPair(x.p, 10.0 * M + N);
}

// The length is in the signature, so the one parameter of the derivative is that, and not the first one of the function.
[Differentiable] float sized<let N : int = 3, let M : int = 2>(float x, no_diff vector<float, M> y) { return x * N; }
[ForwardDerivativeOf(sized)] DifferentialPair<float> sized_forward<let M : int>(DifferentialPair<float> x, vector<float, M> y)
{
    return diffPair(x.p, 1000.0 + M);
}

interface ISized { static int size(); }
struct Small : ISized { static int size() { return 1; } }
struct Large : ISized { static int size() { return 2; } }

struct Box<T : ISized>
{
    // Whoever calls the function has shown that `U` has a size. The derivative asks for less.
    static float packed<U : ISized = Small, each V>(float x) { return x; }
    [PrimalSubstituteOf(packed)] [Differentiable] static float packed_simply<U, each V>(float x) { return x * (10 * T.size() + countof(V)); }
}

// What is written stays as it is.
[Differentiable] float chosen<let N : int = 4>(float x) { return x * N; }
[BackwardDerivativeOf(chosen<4>)] void chosen_back(inout DifferentialPair<float> x, float d) { x = diffPair(x.p, 50.0); }
[Differentiable] float turned<let N : int, let M : int>(float x) { return x * N; }
[BackwardDerivativeOf(turned<B, A>)] void turned_back<let A : int, let B : int>(inout DifferentialPair<float> x, float d) { x = diffPair(x.p, 10.0 * A + B); }

// A parameter that the function does not have is what its default says, and that moves on to a type that does what the constraint asks for, as in a call.
[Differentiable] float plain(float x) { return x; }
[BackwardDerivativeOf(plain)] void plain_back<T : IFloat = int>(inout DifferentialPair<float> x, float d) { x = diffPair(x.p, (T is float) ? 30.0 : 40.0); }

void main()
{
    var x = diffPair(2.0);
    bwd_diff(scaled)(x, 1.0);
    bwd_diff(scaled<7>)(x, 1.0);
    printf("%f %d\n", x.d, seen);
    printf("%f %f\n", fwd_diff(scaled)(diffPair(2.0, 1.0)).d, fwd_diff(scaled<7>)(diffPair(2.0, 1.0)).d);

    bwd_diff(crossed)(x, 1.0);
    printf("%f", x.d);
    bwd_diff(crossed<7, 8>)(x, 1.0);
    printf(" %f\n", x.d);

    printf("%f", fwd_diff(sized)(diffPair(2.0, 1.0), float3(0)).d);
    printf(" %f\n", fwd_diff(sized<7>)(diffPair(2.0, 1.0), float3(0)).d);

    x = diffPair(2.0);
    bwd_diff(Box<Large>::packed)(x, 1.0);
    printf("%f", x.d);
    x = diffPair(2.0);
    bwd_diff(Box<Small>::packed<Large, int, float, int>)(x, 1.0);
    printf(" %f\n", x.d);

    bwd_diff(chosen)(x, 1.0);
    printf("%f", x.d);
    x = diffPair(2.0);
    bwd_diff(chosen<7>)(x, 1.0);
    printf(" %f\n", x.d);
    bwd_diff(turned<7, 8>)(x, 1.0);
    printf("%f", x.d);
    bwd_diff(plain)(x, 1.0);
    printf(" %f\n", x.d);
}
