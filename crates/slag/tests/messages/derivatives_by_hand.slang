// What a type says about its own derivative has to fit to what every derivative needs.
struct Wrong : IDifferentiable
{
    float v;
    [Differentiable] static int dzero() { return 1; }
}
struct Few : IDifferentiable
{
    float v;
    [Differentiable] static Differential dadd(Differential a) { return a; }
}
struct Member : IDifferentiable
{
    float v;
    [Differentiable] Differential dzero() { return {}; }
}
struct Field : IDifferentiable { float v; float dadd; }
struct Named : IDifferentiable { float v; int Differential; }
struct Written : IDifferentiable
{
    float v;
    [Differentiable] static Differential dadd(inout Differential a, Differential b) { return a; }
}
struct Itself : IDifferentiable { typealias Differential = Differential; float v; }
struct Circle : IDifferentiable { typealias Differential = Circle.Differential; float v; }
float early(Sooner.Differential d) { return d.v; }
struct Sooner : IDifferentiable { typealias Differential = This.Differential; float v; }
struct Early : IDifferentiable { float v; }
extension Early { [Differentiable] static int dzero() { return 1; } }

// These fit.
struct Whole : IDifferentiable
{
    typealias Differential = Whole;
    float v;
    [Differentiable] static Whole dzero() { return { 0 }; }
    [Differentiable] static Whole dadd(Whole a, Whole b) { return { a.v + b.v }; }
}
struct Generic : IDifferentiable
{
    float v;
    [Differentiable] static Differential dadd<T>(T a, T b) { return {}; }
}

interface IAct { void act(); float size(); This made(); }
struct Actor : IAct
{
    int act() { return 1; }
    int size(float scale) { return 1; }
    static This made() { return {}; }
}
