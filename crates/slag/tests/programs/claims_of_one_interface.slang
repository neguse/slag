// Several declarations can claim one interface for a type, directly or through an interface that inherits from it.
// The members of the first claim count for all of them, so a later one does not have to bring its own.
interface IMade { static This make(float v); }
interface IMadeWithDerivative : IMade, IDifferentiable
{
    [Differentiable]
    static This made(float v);
}
interface IDoubled : IMadeWithDerivative
{
    [Differentiable]
    This doubled();
}

struct Value<T : __BuiltinFloatingPointType> : IDifferentiable { T x; }
extension<T : __BuiltinFloatingPointType> Value<T> : IMade
{
    static This make(float v) { This r; r.x = T(v); return r; }
    static This made(float v) { This r; r.x = T(v * 100); return r; }
}
extension<T : __BuiltinFloatingPointType> Value<T> : IMadeWithDerivative
{
    [Differentiable]
    static This made(float v) { This r; r.x = T(v * 10); return r; }
}
extension<T : __BuiltinFloatingPointType> Value<T> : IDoubled
{
    [Differentiable]
    This doubled() { This r; r.x = x + x; return r; }
}

T make<T : IMade>(float v) { return T.make(v); }
[Differentiable]
T made<T : IMadeWithDerivative>(float v) { return T.made(v); }
[Differentiable]
T doubled<T : IDoubled>(float v) { return T.made(v).doubled(); }

void main()
{
    let x = 3.0f;
    printf("%f %f %f\n", make<Value<float>>(x).x, made<Value<float>>(x).x, doubled<Value<float>>(x).x);
    let d = fwd_diff(doubled<Value<float>>)(diffPair(x, 1.0f));
    printf("%f %f\n", d.p.x, d.d.x);
}
