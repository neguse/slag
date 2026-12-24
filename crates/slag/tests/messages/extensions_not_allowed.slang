// experimental: no
[Differentiable]
float square(float x) { return x * x; }

__func_extension fwd_diff(square)(DifferentialPair<float> x) -> DifferentialPair<float>
{
    return x;
}
