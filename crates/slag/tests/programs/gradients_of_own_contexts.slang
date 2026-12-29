// Reverse derivatives that a program writes itself. What the first half keeps for the second one is an object of any type that can be called.
float square(float x) { return x * x; }
float cube(float x) { return x * x * x; }
float scaled(float x, no_diff float k) { return x * k; }
float times(float x, int k) { return x * k; }
float added(float x) { return x + x; }
float half_of(float x) { return x / 2; }
float third(float x) { return x / 3; }
float fourth(float x) { return x / 4; }
float fifth(float x) { return x / 5; }
void change(inout float x) { x = x * x; }
T squared<T : IFloat>(T x) { return x * x; }
struct Factor { float s; float apply(float x) { return s * x; } static float still(float x) { return x * x; } }

// The function of the context can be one of the type, of its base, of an extension, generic, or have more parameters than it needs.
struct Kept { float a; void operator()(out float dx, float d) { dx = a * d; } }
struct Inherited : Kept { __init(float x) { a = x; } }
struct Static { float a; static void operator()(out float dx, float d) { dx = 10 * d; } }
struct Late { float a; }
extension Late { void operator()(out float dx, float d) { dx = a * d + 100; } }
struct Generic { float a; void operator()<T>(out float dx, T d) { dx = a + 1000; } }
struct Long { float a; void operator()(out float dx, float d, float more = 0.5) { dx = a * d + more; } }
struct Used { float a; [mutating] void operator()(out float dx, float d) { dx = a * d; a = 0; } }
struct Several { float a; void operator()(float q) {} void operator()(out float dx, float d) { dx = a * d + 7; } }
struct Of<T : IFloat> where T.Differential == T { T a; void operator()(out T dx, T d) { dx = a * d + a; } }

// The attributes of functions can stand before it.
[ForceInline] __func_extension __apply(square)(float x) -> Tuple<float, Kept> { return makeTuple(x * x, Kept(x * 2)); }
__func_extension __apply(cube)(float x) -> Tuple<float, Inherited> { return makeTuple(x * x * x, Inherited(x * x * 3)); }
__func_extension __apply(added)(float x) -> Tuple<float, Static> { return makeTuple(x + x, Static(x)); }
__func_extension __apply(half_of)(float x) -> Tuple<float, Late> { return makeTuple(x / 2, Late(0.5)); }
__func_extension __apply(third)(float x) -> Tuple<float, Generic> { return makeTuple(x / 3, Generic(x)); }
__func_extension __apply(fourth)(float x) -> Tuple<float, Long> { return makeTuple(x / 4, Long(0.25)); }
__func_extension __apply(fifth)(float x) -> Tuple<float, Several> { return makeTuple(x / 5, Several(0.2)); }
__func_extension<T : IFloat> __apply(squared<T>)(T x) -> Tuple<T, Of<T>> where T.Differential == T { return makeTuple(x * x, Of<T>(x)); }

// What has no derivative comes as 'none', also the object of a method.
struct Second { float k; void operator()(out float dx, __none_t k, float d) { dx = this.k * d; } }
struct Method { float s; void operator()(__none_t self, out float dx, float d) { dx = s * d; } }
__func_extension __apply(scaled)(float x, no_diff float k) -> Tuple<float, Second> { return makeTuple(x * k, Second(k)); }
__func_extension __apply(times)(float x, int k) -> Tuple<float, Second> { return makeTuple(x * k, Second(k + 0.5)); }
__func_extension __apply(Factor.apply)(float x) -> Tuple<float, Method> { return makeTuple(this.s * x, Method(this.s)); }

// A whole derivative may give something back, and nobody gets it.
[noinline] __func_extension bwd_diff(Factor.still)(inout DifferentialPair<float> x, float d) -> int3 { x = diffPair(x.p, 7 * d); return 1; }

[Differentiable] float all(float x, no_diff float k)
{
    Factor f = { k };
    return square(x) + cube(x) + scaled(x, k) + f.apply(x) + Factor.still(x);
}

void main()
{
    var x = diffPair(2.0, 0.0);
    bwd_diff(square)(x, 1.0); printf("%f ", x.d);
    bwd_diff(cube)(x, 1.0); printf("%f ", x.d);
    bwd_diff(added)(x, 1.0); printf("%f ", x.d);
    bwd_diff(half_of)(x, 1.0); printf("%f\n", x.d);
    bwd_diff(third)(x, 1.0); printf("%f ", x.d);
    bwd_diff(fourth)(x, 1.0); printf("%f ", x.d);
    bwd_diff(fifth)(x, 1.0); printf("%f ", x.d);
    bwd_diff(squared<float>)(x, 1.0); printf("%f\n", x.d);
    bwd_diff(scaled)(x, 3.0, 1.0); printf("%f ", x.d);
    bwd_diff(times)(x, 3, 1.0); printf("%f ", x.d);
    Factor f = { 5 };
    bwd_diff(Factor.apply)(f, x, 1.0); printf("%f ", x.d);
    bwd_diff(Factor.still)(x, 2.0); printf("%f\n", x.d);
    bwd_diff(all)(x, 3.0, 1.0); printf("%f\n", x.d);
}
