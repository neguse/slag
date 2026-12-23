// Derivatives through values of interfaces, where only the running program knows which function is called.

interface IShape : IDifferentiable
{
    [Differentiable] float area(float scale);
}
struct Point : IShape
{
    float unused;
    [Differentiable] float area(float scale) { return unused; }
}
struct Square : IShape
{
    float side;
    float rest;
    [Differentiable] float area(float scale) { return side * side * scale + rest; }
}
struct Rect : IShape
{
    float w;
    float h;
    [Differentiable] float area(float scale) { return w * h * scale * scale; }
}

[Differentiable] float weigh(IShape s, float x) { return s.area(x) * x; }

// The derivative also goes into the value and out of it again.
[Differentiable] float choose(float a, float x, no_diff int which)
{
    IShape s;
    if (which == 0)
        s = Point(a);
    else if (which == 1)
        s = Square(a, x);
    else
        s = Rect(a, a * 2);
    return weigh(s, x);
}

// The types behind the associated type depend on the value as well.
interface IPart { [Differentiable] float weigh(float x); }
interface IWhole
{
    associatedtype Part : IPart;
    Part part(float k);
    [Differentiable] float calc(float x);
    [ForwardDifferentiable] static float twice(float x);
}
struct Small : IPart
{
    float k;
    [Differentiable] [NoDiffThis] float weigh(float x) { return k * x; }
}
struct Large : IPart
{
    float2 k;
    [Differentiable] [NoDiffThis] float weigh(float x) { return dot(k, float2(x, x * x)); }
}
struct One : IWhole
{
    typealias Part = Small;
    Part part(float k) { return { k }; }
    [Differentiable] [NoDiffThis] float calc(float x) { return x * x; }
    [ForwardDifferentiable] static float twice(float x) { return x * x * x; }
}
struct Two : IWhole
{
    typealias Part = Large;
    float b;
    Part part(float k) { return { float2(k, b) }; }
    [Differentiable] [NoDiffThis] float calc(float x) { return sin(x) * b; }
    [ForwardDifferentiable] static float twice(float x) { return x * x; }
}
[Differentiable] float product(IWhole f, float x)
{
    let p = no_diff f.part(3.0);
    return p.weigh(x) * f.calc(x);
}

// The way back needs what the calls in the loop have written.
interface ILight
{
    [Differentiable] float3 emit(float3 p, inout float energy);
    float power();
}
struct Lamp : ILight
{
    float3 at;
    float k;
    float power() { return k; }
    [Differentiable] [NoDiffThis] float3 emit(float3 p, inout float energy)
    {
        let d = p - at;
        let r = dot(d, d);
        energy *= r;
        return k * d / (r + 1);
    }
}
struct Sun : ILight
{
    float3 dir;
    float power() { return 7; }
    [Differentiable] [NoDiffThis] float3 emit(float3 p, inout float energy)
    {
        energy += dot(p, dir);
        return dir * p;
    }
}
[Differentiable] float scene(ILight l, float3 p, no_diff int n)
{
    float energy = 1;
    float3 sum = 0;
    [MaxIters(3)]
    for (int i = 0; i < n; i++)
        sum += l.emit(p * (i + 1), energy) * no_diff l.power();
    return dot(sum, sum) * energy;
}

// One type says how to go back, and the other one that there is nothing to go back to.
interface IRule { [Differentiable] float calc(float x); }
struct Given : IRule
{
    [Differentiable] [BackwardDerivative(back)] float calc(float x) { return x * x; }
    void back(inout DifferentialPair<float> x, float d) { x = diffPair(x.p, 100 * d); }
}
struct Fixed : IRule
{
    [TreatAsDifferentiable] float calc(float x) { return x * 2; }
}
[Differentiable] float ruled(IRule r, float x) { return r.calc(x) * x; }

void main()
{
    for (int i = 0; i < 3; i++)
    {
        var a = diffPair(3.0);
        var x = diffPair(2.0);
        bwd_diff(choose)(a, x, i, 1.0);
        printf("%.3f %.3f\n", a.d, x.d);
        if (i == 0)
            continue;
        let p = fwd_diff(choose)(diffPair(3.0, 1.0), diffPair(2.0, 0.5), i);
        printf("%.3f %.3f\n", p.p, p.d);
    }
    for (int i = 0; i < 2; i++)
    {
        IWhole f;
        if (i == 0)
            f = One();
        else
            f = Two(5.0);
        let p = fwd_diff(product)(f, diffPair(2.0, 1.0));
        var x = diffPair(2.0);
        bwd_diff(product)(f, x, 1.0);
        printf("%.3f %.3f %.3f\n", p.p, p.d, x.d);
        printf("%.3f\n", f.twice.fwd_diff(diffPair(1.5, 1.0)).d);
    }
    for (int i = 0; i < 2; i++)
    {
        ILight l;
        if (i == 0)
            l = Lamp(float3(0.5, 1, -1), 2.0);
        else
            l = Sun(float3(0.2, 0.3, 0.1));
        let v = fwd_diff(scene)(l, diffPair(float3(1, 2, 3), float3(1, 0.5, 0)), 2);
        var p = diffPair(float3(1, 2, 3));
        bwd_diff(scene)(l, p, 2, 1.0);
        printf("%.3f %.3f\n%.3f %.3f %.3f\n", v.p, v.d, p.d.x, p.d.y, p.d.z);
    }
    for (int i = 0; i < 2; i++)
    {
        IRule r;
        if (i == 0)
            r = Given();
        else
            r = Fixed();
        let v = fwd_diff(ruled)(r, diffPair(3.0, 1.0));
        var x = diffPair(3.0);
        bwd_diff(ruled)(r, x, 1.0);
        printf("%.3f %.3f %.3f\n", v.p, v.d, x.d);
    }
}
