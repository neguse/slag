module given;

export public float marked(float x) { return x; }
export public [ForwardDifferentiable] float unmarked(float x) { return x; }
export public [Differentiable] float kept(float x, float y) { return x * y; }
[ForwardDerivative(otherWay)] export public float given(float x) { return x; }
public DifferentialPair<float> otherWay(DifferentialPair<float> x) { return x; }

export public struct Shade
{
    float turn(float x) { return x; }
    DifferentialPair<float> turned(DifferentialPair<float> x) { return x; }
}
