module wanted;

/// Where the definitions are imported too, their names mean those.
public typedef Shade Shadow;
public typedef Turned Spun;
public typedef Even Flat;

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

public extern struct Turned : IDifferentiable { public float x; public int n; }
public float fifth(Turned t) { Turned.Differential d = {}; return d.x + t.x; }

/// Here it is its own derivative, and there it is not.
public extern struct Even : IDifferentiable { public float x; }
[Differentiable]
public float sixth(Even e) { return e.x; }
public float sixthForward(Even e) { return fwd_diff(sixth)(diffPair(e, e)).d; }
