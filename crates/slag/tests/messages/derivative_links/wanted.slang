module wanted;

public extern [Differentiable] float marked(float x);
public extern float unmarked(float x);
public extern [Differentiable] float kept(no_diff float x, float y);
[ForwardDerivative(oneWay)] public extern float given(float x);
public DifferentialPair<float> oneWay(DifferentialPair<float> x) { return x; }

public extern struct Shade
{
    [ForwardDerivative(turned)] float turn(float x);
    DifferentialPair<float> turned(DifferentialPair<float> x);
}

[Differentiable]
public float first(float x) { return marked(x) + no_diff(unmarked(x)); }
public float second(float x) { return fwd_diff(kept)(x, diffPair(x, 1.0)).d; }
[ForwardDifferentiable]
public float third(float x) { return given(x); }
[ForwardDifferentiable]
public float fourth(no_diff Shade s, float x) { return s.turn(x); }
