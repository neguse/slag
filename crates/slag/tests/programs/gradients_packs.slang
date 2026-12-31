// Derivatives of functions that take packs and other functions.
interface IPart : IDifferentiable { [Differentiable] float get(); }
extension float : IPart { [Differentiable] float get() { return this; } }
struct Disc : IPart { float r; int n; [Differentiable] float get() { return 3 * r * r * r; } }
struct Box : IPart { float a; float b; [Differentiable] float get() { return a * b; } }

[Differentiable] float squares<each T : IPart>(expand each T xs)
{
    float s = 0;
    expand s += (each xs).get() * (each xs).get();
    return s;
}
[Differentiable] float of_parts(float x)
{
    Disc d; d.r = x; d.n = 4;
    Box b; b.a = x; b.b = x * x;
    return squares(x, d, b);
}

// Several uses of a pack, a pack that is passed on, a tuple with a pack, and one that has no elements.
[Differentiable] float folded<each T : IPart>(expand each T xs)
{
    float s = 0;
    expand s = s * 2 + (each xs).get();
    return s;
}
[Differentiable] float two<each T : IPart, each U : IPart>(Tuple<expand each T> a, expand each U b)
{
    return folded(expand each a) * folded(expand each b) + squares<>();
}
[Differentiable] float of_two(float x, float y) { return two(makeTuple(x, y), y, x, x * y); }

// A pack in a field, and a tuple of vectors that a function gives back.
struct Weighed<each T : IDifferentiable> : IDifferentiable { Tuple<expand each T> all; float w; }
[Differentiable] float weigh<each T : IPart>(Weighed<expand each T> s)
{
    float r = 0;
    expand r += (each s.all).get() * s.w;
    return r;
}
[Differentiable] float of_field(float x, float y)
{
    Weighed<float, float> s;
    s.all = makeTuple(x, y);
    s.w = x;
    return weigh(s);
}
[Differentiable] Tuple<expand each T> same<each T : IDifferentiable>(expand each T xs) { return makeTuple(expand each xs); }
[Differentiable] float of_vector(float x, float3 v)
{
    let t = same(v, x);
    return dot(t._0, float3(1, 2, 3)) * t._1;
}

// A pack in a loop, and one whose elements have no derivatives.
[Differentiable] float power<each T : IPart>(expand each T xs)
{
    float r = 1;
    [MaxIters(3)] for (int i = 0; i < 3; i++) { expand r *= (each xs).get(); }
    return r;
}
[Differentiable] float counted<each T>(float x, expand each T n) where T == int
{
    float r = x;
    expand r = r * x + each n;
    return r;
}
[Differentiable] float of_loop(float x) { return power(x, x) + counted(x, 1, 2, 3); }

// Values that can be called like functions.
struct Mul : IDifferentiableFunc<float, float, float>
{
    [Differentiable] float operator()(float x, float y) { return x * x * y; }
}
[Differentiable] TR call<TR : IDifferentiable, each TP : IDifferentiable>(IDifferentiableFunc<TR, TP> f, expand each TP p)
{
    return f(expand each p);
}
[Differentiable] float of_value(float x) { return call<float, float, float>(Mul(), x, x); }

// A function in a parameter counts as constant.
float plain(float x) { return x + 1; }
[Differentiable] float scaled(functype(float) -> float w, float x) { return x * no_diff w(x); }
[Differentiable] float passed_on(functype(float) -> float w, float x) { return scaled(w, x) * x; }
[Differentiable] float of_function(float x)
{
    let add = (float y) => y + x;
    return passed_on(plain, x) + x * no_diff add(1);
}

// Derivatives that are given for such functions.
[ForwardDerivative(applied_forward)]
[BackwardDerivative(applied_backward)]
float applied(functype(float) -> float w, float x) { return w(x); }
DifferentialPair<float> applied_forward(functype(float) -> float w, DifferentialPair<float> x)
{
    return diffPair(w(x.p), 10 * w(x.p) * x.d);
}
void applied_backward(functype(float) -> float w, inout DifferentialPair<float> x, float d)
{
    x = diffPair(x.p, 100 * w(x.p) * d);
}
[Differentiable] float of_given(float x) { return applied(plain, x * x); }
[Differentiable] float tripled<each T : IPart>(expand each T xs)
{
    float r = 0;
    expand r += (each xs).get() * 3;
    return r;
}
[PrimalSubstitute(tripled)] float replaced<each T : IPart>(expand each T xs) { return squares(expand each xs); }
[Differentiable] float of_replaced(float x) { return replaced(x, x * x); }

// Functions without a result, and an 'expand' in what another one repeats.
[Differentiable] void add(float x, inout float r) { r = r * x + x; }
[Differentiable] void add_all<each T : IPart>(inout float r, expand each T xs) { expand add((each xs).get(), r); }
[Differentiable] float of_changes(float x, float y)
{
    float r = x;
    add_all(r, x, y, x * y);
    return r;
}
[Differentiable] float row<each T : IPart>(float a, expand each T xs)
{
    float r = a;
    expand r = r * a + (each xs).get();
    return r;
}
[Differentiable] float table<each T : IPart, each U : IPart>(Tuple<expand each T> a, Tuple<expand each U> b)
{
    float r = 0;
    expand r += row((each a).get(), expand each b);
    return r;
}
[Differentiable] float of_table(float x, float y) { return table(makeTuple(x, y), makeTuple(y, x, x)); }

// Errors that do not leave the function, and what runs at the end of a block.
enum Problem { negative }
float checked(float x) throws Problem { if (x < 0) throw Problem.negative; return x * x; }
[Differentiable] float of_errors(float x)
{
    float r = 1;
    do { r = detach(try checked(x)); } catch { return x; }
    return r * x;
}
[Differentiable] void doubled(float x, inout float r)
{
    defer r = r * 2;
    { defer r = r * x; r = r + 1; }
}
[Differentiable] float of_defer(float x) { float r = x; doubled(x, r); return r; }

struct Packed : IDifferentiable { int a : 4; int b : 12; float x; float y; }
[Differentiable] float unpacked(Packed p) { return p.x * p.x * p.a + p.y; }
[Differentiable] float of_bits(float x)
{
    Packed p;
    p.a = 3;
    p.b = 77;
    p.x = x;
    p.y = x * 2;
    return unpacked(p) + (float)p.b;
}

// The derivative of a type that keeps a pack, when the promise for its elements is inherited.
struct Kept<each T : IPart> : IPart
{
    Tuple<expand each T> parts;
    float scale;
    [Differentiable] float get()
    {
        float product = scale;
        expand product *= (each parts).get();
        return product;
    }
}
[Differentiable] float of_kept(float x)
{
    Kept<float, float> k;
    k.parts = makeTuple(x, x * x);
    k.scale = x;
    return k.get() * k.parts._1;
}

extension<each T : IPart> Tuple<expand each T> : IPart
{
    [Differentiable] float get()
    {
        float product = 1;
        expand product *= (each this).get();
        return product;
    }
}
[Differentiable] float sum_of<each T : IPart>(expand each T parts)
{
    float sum = 0;
    expand sum += (each parts).get();
    return sum;
}
[Differentiable] float of_tuples(float x)
{
    Tuple<float, float> all[2];
    all[0] = makeTuple(x, x * x);
    all[1] = makeTuple(x * 3, 1.0);
    return sum_of(x, all[0], makeTuple(all[1], x));
}

#define SHOW(f, x) \
    { \
        var a = diffPair(x); \
        bwd_diff(f)(a, 1.0); \
        printf("%f %f\n", fwd_diff(f)(diffPair(x, 1.0)).d, a.d); \
    }
#define SHOW2(f, x, y) \
    { \
        var a = diffPair(x); \
        var b = diffPair(y); \
        bwd_diff(f)(a, b, 1.0); \
        printf("%f %f ", fwd_diff(f)(diffPair(x, 1.0), diffPair(y, 0.0)).d, a.d); \
        printf("%f %f\n", fwd_diff(f)(diffPair(x, 0.0), diffPair(y, 1.0)).d, b.d); \
    }

// Nothing says what the packs of these two are, so they are empty.
float cubed(float x) { return x * x * x; }
[BackwardDerivativeOf(cubed)]
void cubed_back<each T>(inout DifferentialPair<float> x, float d) { x = diffPair(x.p, 100.0 * d); }

float halved(float x) { return x / 2; }
[PrimalSubstituteOf(halved)] [Differentiable]
float halved_substitute<each T>(float x) { return 200.0 * x; }

void main()
{
    SHOW(of_parts, 1.0)
    SHOW2(of_two, 3.0, 5.0)
    SHOW2(of_field, 3.0, 5.0)
    var v = diffPair(float3(1, 1, 2));
    var x = diffPair(3.0);
    bwd_diff(of_vector)(x, v, 1.0);
    printf("%f %f %f %f\n", x.d, v.d.x, v.d.y, v.d.z);
    SHOW(of_loop, 2.0)
    SHOW(of_value, 3.0)
    SHOW(of_function, 3.0)
    SHOW(of_given, 3.0)
    SHOW(of_replaced, 3.0)
    SHOW2(of_changes, 2.0, 3.0)
    SHOW2(of_table, 2.0, 3.0)
    SHOW(of_errors, 3.0)
    SHOW(of_errors, -3.0)
    SHOW(of_defer, 3.0)
    SHOW(of_bits, 3.0)
    SHOW(of_kept, 3.0)
    SHOW(of_tuples, 3.0)

    // The names of the derivatives, each with a pack.
    printf("%f\n", fwd_diff(squares<float, float>)(diffPair(3.0, 1.0), diffPair(5.0, 1.0)).d);
    printf("%f\n", fwd_diff(call<float, float, float>)(Mul(), diffPair(3.0, 1.0), diffPair(5.0, 0.5)).d);
    x = diffPair(3.0);
    bwd_diff(passed_on)(plain, x, 1.0);
    printf("%f\n", x.d);

    x = diffPair(3.0);
    bwd_diff(cubed)(x, 1.0);
    printf("%f\n", x.d);
    SHOW(halved, 3.0)
}
