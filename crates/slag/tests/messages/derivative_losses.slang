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

// The type of a function in a parameter does not say whether there is a derivative, and a lambda has none.
[Differentiable] float by_function(functype(float) -> float f, float x) { return f(x) * x; }
[Differentiable] float by_lambda(float x)
{
    let twice = (float y) => y * 2;
    return twice(x);
}

// What is repeated for a pack.
interface IPart : IDifferentiable { [Differentiable] float get(); }
[Differentiable] float by_pack<each T : IPart>(expand each T parts)
{
    float sum = 0;
    expand sum += plain((each parts).get());
    return sum;
}

// All of these say that they mean it.
[Differentiable] float function_on_purpose(functype(float) -> float f, float x) { return no_diff f(x) * x; }
[Differentiable] float on_purpose(float x) { buffer[0] = detach(x); return no_diff(plain(x)); }

void main() { }
