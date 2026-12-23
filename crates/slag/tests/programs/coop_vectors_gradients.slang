// Derivatives of functions that compute with cooperative vectors.

typealias V = CoopVec<float, 3>;

void show(NativeString name, V v) { printf("%s: %.4f %.4f %.4f\n", name, v[0], v[1], v[2]); }

[Differentiable]
V operators(V x, V y) { return -(x * y - x / y) + x * V(2.0); }

[Differentiable]
V functions(V x, V y)
{
    let a = exp(x * V(0.5)) + log(y) * tanh(x);
    let b = max(x, y) - min(x * y, x) + clamp(x, V(0.5), V(1.75));
    return a * b + sin(x) * cos(y) + fma(atan(x), log2(y), exp2(x) - exp10(y * V(0.1)));
}

// The elements are written one after the other, and one of them twice.
[Differentiable]
V elements(V x, float s)
{
    V v = { s, s, s };
    [ForceUnroll]
    for (int i = 0; i < 3; i++)
        v[i] = v[i] * x[2 - i];
    v[1] = x[1] * x[1];
    return v;
}

[Differentiable]
V chosen(V x, V y)
{
    V v = x;
    [MaxIters(4)]
    for (int i = 0; i < 4; i++)
    {
        if (x[0] * i > 2.0)
            break;
        v = v * y + x;
    }
    return v;
}

[Differentiable]
float all<T : __BuiltinFloatingPointType, let N : int>(CoopVec<T, N> v)
{
    float sum = 0.0;
    [ForceUnroll]
    for (int i = 0; i < N; i++)
        sum += __realCast<float>(v[i]) * (i + 1);
    return sum;
}

[Differentiable]
float converted(float x)
{
    CoopVec<float, 2> v = { x, x * x };
    CoopVec<double, 2> d;
    d.copyFrom(v);
    vector<float, 2> plain = { v[1], v[0] };
    return all(v) * x + float(d[1] * d[0]) + plain.x * plain.y;
}

// Nothing is known about how a layer changes, so the program says it.
[BackwardDerivative(scaledBack)]
V scaled(V x) { return x * V(3.0, 5.0, 7.0); }
void scaledBack(inout DifferentialPair<V> x, V.Differential d)
{
    show("  arrives", d);
    x = diffPair(x.p, d * V(3.0, 5.0, 7.0));
}
[Differentiable]
V layers(V x, V y) { return scaled(scaled(x) + y) * y; }

struct Weights : IDifferentiable
{
    V weights;
    float bias;
}
[Differentiable]
float neuron(Weights w, V input) { return all(w.weights * input) + w.bias * w.bias; }

void both(NativeString name, V p, V d, DifferentialPair<V> x, DifferentialPair<V> y)
{
    show(name, p);
    show("  forward", d);
    show("  first", x.d);
    show("  second", y.d);
}

#define CHECK(NAME) \
    { \
        let f = fwd_diff(NAME)(diffPair(x, V(1.0, 0.0, 0.5)), diffPair(y, V(0.0, 1.0, 0.25))); \
        var a = diffPair(x); var b = diffPair(y); \
        bwd_diff(NAME)(a, b, V(1.0, 2.0, 3.0)); \
        both(#NAME, f.p, f.d, a, b); \
    }

void main()
{
    let x = V(1.0, 2.0, 0.25);
    let y = V(3.0, 1.5, 0.75);
    CHECK(operators)
    CHECK(functions)
    CHECK(chosen)
    CHECK(layers)

    let f = fwd_diff(elements)(diffPair(x, V(1.0, 0.0, 0.5)), diffPair(2.0, 1.0));
    var a = diffPair(x);
    var s = diffPair(2.0);
    bwd_diff(elements)(a, s, V(1.0, 2.0, 3.0));
    show("elements", f.p);
    show("  forward", f.d);
    show("  first", a.d);
    printf("  second: %g\n", s.d);

    var c = diffPair(1.5);
    bwd_diff(converted)(c, 1.0);
    printf("converted: %.4f %.4f %.4f\n", converted(1.5), fwd_diff(converted)(diffPair(1.5, 1.0)).d, c.d);

    Weights weights = { x, 0.5 };
    var w = diffPair(weights);
    var input = diffPair(y);
    bwd_diff(neuron)(w, input, 2.0);
    show("weights", w.d.weights);
    printf("bias: %g\n", w.d.bias);
    show("input", input.d);
}
