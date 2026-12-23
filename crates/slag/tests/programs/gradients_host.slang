// Derivatives of functions that use values which the host sets. None of them depends on a parameter.
[[vk::constant_id(0)]] const float SCALE = 2.0;
[[vk::constant_id(1)]] const int COUNT = 3;
[SpecializationConstant] const float WEIGHT = 0.5;
static const float OFFSET = SCALE * 3 + 1;

[Differentiable] float scaled(float x) { return x * x * SCALE; }
[Differentiable] float shifted(float x) { return x * x * OFFSET + SCALE; }
[Differentiable] float weighted(float x, float by = SCALE) { return COUNT > 2 ? x * by * WEIGHT : x; }
[Differentiable] float both(float x) { return weighted(x) + weighted(x, x); }
[Differentiable] float repeated(float x)
{
    float product = 1;
    [MaxIters(4)] for (int i = 0; i < COUNT; i++) product *= x;
    return product;
}

#define SHOW(f, x) \
    { \
        var a = diffPair(x); \
        bwd_diff(f)(a, 1.0); \
        printf("%f %f\n", fwd_diff(f)(diffPair(x, 1.0)).d, a.d); \
    }

void main()
{
    SHOW(scaled, 3.0)
    SHOW(shifted, 3.0)
    SHOW(both, 3.0)
    SHOW(repeated, 3.0)
}
