// Places where a derivative gets lost without a word in the source.
struct Plain { float v; }
RWStructuredBuffer<float> buffer;
static float global;
float plain(float x) { return x * 2; }

[Differentiable] float through_a_call(float x) { return plain(x); }
[Differentiable] float through_a_buffer(float x) { buffer[0] = x; return x; }
[Differentiable] float through_a_global(float x) { global = x; return x; }
[Differentiable] void to_a_struct(float x, inout Plain p) { p.v = x; }
[Differentiable] float in_a_loop(float x, int n)
{
    for (int i = 0; i < n; i++) x *= x;
    return x;
}
[Differentiable] float back(float x) { return x * x; }
[Differentiable] float twice(float x)
{
    var p = diffPair(x);
    bwd_diff(back)(p, 1.0f);
    return p.d;
}

// A parameter without a derivative stays one when the function writes to it.
struct Ray : IDifferentiable { float2 at; float length; }
[Differentiable] void square(inout float x) { x *= x; }
[Differentiable] float part_of_a_parameter(no_diff Ray r, float x) { r.length = x; return r.length * x; }
[Differentiable] float parameter_for_a_call(no_diff float p, float x) { square(p); return p * x; }
[Differentiable] float copy_of_a_parameter(no_diff float p, float x) { Plain c; p = x; c.v = p; return c.v * x; }

// The type of a function in a parameter does not say whether there is a derivative, and a lambda has none.
[Differentiable] float by_function(functype(float) -> float f, float x) { return f(x) * x; }
[Differentiable] float by_lambda(float x)
{
    let twice = (float y) => y * 2;
    return twice(x);
}

// A derivative that the program gives can come from a buffer, unless the functions promise to look only at their arguments.
void add_to_buffer(uint i, float d) { buffer[i] += d; }
[BackwardDerivative(add_to_buffer)] float from_buffer(uint i) { return buffer[i]; }
[__readNone] void double_back(inout DifferentialPair<float> x, float d) { x = diffPair(x.p, 2 * d); }
[__readNone] [BackwardDerivative(double_back)] float double_pure(float x) { return 2 * x; }
[Differentiable] void loses_what_a_buffer_gives(uint i, no_diff out Plain p) { p = {}; p.v = from_buffer(i); }
[Differentiable] void has_nothing_to_lose(no_diff float x, no_diff out Plain p) { p = {}; p.v = double_pure(x); }

// What is repeated for a pack.
interface IPart : IDifferentiable { [Differentiable] float get(); }
[Differentiable] float by_pack<each T : IPart>(expand each T parts)
{
    float sum = 0;
    expand sum += plain((each parts).get());
    return sum;
}

// Who calls these through the interface does not know that what they change has a derivative.
interface ICounter
{
    [Differentiable] [mutating] float add(float x);
    [Differentiable] static void start(out This c, float x);
    [Differentiable] static float with(This c, float x);
}
struct Counter : ICounter, IDifferentiable
{
    float sum;
    [Differentiable] [mutating] float add(float x) { sum += x; return sum; }
    [Differentiable] static void start(out Counter c, float x) { c.sum = x; }
    [Differentiable] static float with(Counter c, float x) { return c.sum + x; }
}

// All of these say that they mean it.
[Differentiable] float function_on_purpose(functype(float) -> float f, float x) { return no_diff f(x) * x; }
[Differentiable] float on_purpose(float x) { buffer[0] = detach(x); return no_diff(plain(x)); }
[Differentiable] float whole_parameter(no_diff Ray r, float x)
{
    Plain p = {};
    [MaxIters(2)] for (int i = 0; i < 2; i++)
    {
        p.v = r.length;
        r = Ray(float2(x), x);
    }
    return p.v * x;
}

void main() { }
