// experimental: no
[Differentiable]
float square(float x) { return x * x; }

__func_extension fwd_diff(square)(DifferentialPair<float> x) -> DifferentialPair<float>
{
    return x;
}

// Nobody looks into it either, so what is wrong there stops nothing.
__func_extension fwd_diff(missing)(Missing x, float x = missing) -> DifferentialPair<float>
{
    return missing(x);
}
