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

// All of these say that they mean it.
[Differentiable] float on_purpose(float x) { buffer[0] = detach(x); return no_diff(plain(x)); }

void main() { }
