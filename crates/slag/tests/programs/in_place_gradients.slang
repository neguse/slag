// A derivative goes through a function without one when its body stands in the place of the call.

[ForceInline] float square(float x) { return x * x; }
[noinline] float squareElsewhere(float x) { return x * x; }
[ForceInline] void squareInto(float x, out float r) { r = x * x; }
[ForceInline] float twoLevels(float x) { return square(x) + square(x); }
[ForceInline] float marksDoNotCount(no_diff float x) { return x * x; }
[ForceInline] no_diff float marksCount(float x) { return x * x; }
[__unsafeForceInlineEarly] float early(float x) { return x * x; }
[ForceInline] [BackwardDerivative(oddBackward)] float odd(float x) { return x * x; }
void oddBackward(inout DifferentialPair<float> x, float d) { x = diffPair(x.p, 100 * d); }

[ForceInline] float repeated(float x)
{
    float r = 1;
    [MaxIters(3)] for (int i = 0; i < 3; i++)
        r = r * x;
    return r;
}

struct Line : IDifferentiable
{
    float slope;
    float start;
    [ForceInline] float at(float x) { return slope * x + start; }
    [ForceInline] [mutating] void move(float by) { start = start + by * by; }
    property float twice { [ForceInline] get { return slope * 2; } }
}

// Through an interface that promises no derivative.
interface IShape
{
    float area(float x);
    float hidden(float x);
    float elsewhere(float x);
    static float unit(float x);
}
struct Disk : IShape
{
    float r;
    [ForceInline] float area(float x) { return x * x * r; }
    // The interface has no such mark, so the function is another one there.
    [ForceInline] float hidden(no_diff float x) { return x * x * r; }
    float elsewhere(float x) { return x * x * r; }
    [ForceInline] static float unit(float x) { return x * x; }
}
[Differentiable] void area<T : IShape>(T t, float x, out float r) { r = t.area(x); }
[Differentiable] void hidden<T : IShape>(T t, float x, out float r) { r = t.hidden(x); }
[Differentiable] void elsewhere<T : IShape>(T t, float x, out float r) { r = t.elsewhere(x); }
[Differentiable] void unit<T : IShape>(T t, float x, out float r) { r = T.unit(x); }

// Operators and functions of the library are instructions, whatever their interface promises.
[Differentiable] void sum<T : IArithmetic>(T a, T b, out T r) where T : IDifferentiable { r = a * b + a; }
struct Pair : IDifferentiable { float a; float b; }

// Returning what a function without a derivative gives would be an error, so it goes through an array.
[Differentiable] float inDirectCall(float x) { float r[1]; r[0] = square(x); return r[0]; }
[Differentiable] float inOtherCall(float x) { float r[1]; r[0] = squareElsewhere(x); return r[0]; }
[Differentiable] float inOut(float x) { float r; squareInto(x, r); return r; }
[Differentiable] float inTwoLevels(float x) { float r[1]; r[0] = twoLevels(x); return r[0]; }
[Differentiable] float inMarkedParameter(float x) { float r[1]; r[0] = marksDoNotCount(x); return r[0]; }
[Differentiable] float inMarkedResult(float x) { float r[1]; r[0] = marksCount(x); return r[0] + x; }
[Differentiable] float inEarly(float x) { return early(x); }
[Differentiable] float inOdd(float x) { return odd(x); }
[Differentiable] float inLoop(float x) { float r[1]; r[0] = repeated(x); return r[0]; }
[Differentiable] float inMethods(float x)
{
    Line l;
    l.slope = x;
    l.start = 1;
    l.move(x);
    float r[2];
    r[0] = l.at(x);
    r[1] = l.twice;
    return r[0] + r[1];
}
[Differentiable] float inInterface(float x) { float r; area(Disk(2), x, r); return r; }
[Differentiable] float inHidden(float x) { float r; hidden(Disk(2), x, r); return r; }
[Differentiable] float inElsewhere(float x) { float r; elsewhere(Disk(2), x, r); return r; }
[Differentiable] float inStatic(float x) { float r; unit(Disk(2), x, r); return r; }
[Differentiable] float inOperators(float x) { float3 r; sum(float3(x), float3(x * x), r); return r.x; }
[Differentiable] float inSameBits(float x) { return asfloat(x * x) + bit_cast<float>(x); }
[Differentiable] float inOtherType(float x)
{
    Pair p = reinterpret<Pair>(float2(x, x * x));
    float2 back = reinterpret<float2>(p);
    return p.a + p.b * 2 + back.y;
}
[Differentiable] float inChoice(float x) { Optional<float> r = select(x > 2, x * x, none); return r.value; }

#define SHOW(F) \
    { \
        var p = diffPair(5.0, 0.0); \
        bwd_diff(F)(p, 1.0); \
        let q = fwd_diff(F)(diffPair(5.0, 1.0)); \
        printf(#F ": %f, %f and %f\n", q.p, q.d, p.d); \
    }

void main()
{
    SHOW(inDirectCall)
    SHOW(inOtherCall)
    SHOW(inOut)
    SHOW(inTwoLevels)
    SHOW(inMarkedParameter)
    SHOW(inMarkedResult)
    SHOW(inEarly)
    SHOW(inOdd)
    SHOW(inLoop)
    SHOW(inMethods)
    SHOW(inInterface)
    SHOW(inHidden)
    SHOW(inElsewhere)
    SHOW(inStatic)
    SHOW(inOperators)
    SHOW(inSameBits)
    SHOW(inOtherType)
    SHOW(inChoice)
}
