// Types whose base has no derivative, and types that get one from an extension although nothing in them changes smoothly.
struct Base { float scale; }
struct Value : Base, IDifferentiable { float v; }
struct Named : Base, IDifferentiable { float v; typealias Differential = Named; }
extension int : IDifferentiable { }
struct Apart { float a; float b; }
extension Apart : IDifferentiable { typealias Differential = Apart; }
enum Kind : IDifferentiable { Plain, Squared }
interface IHeld : IDifferentiable { [Differentiable] float get(); }
struct Held : IHeld { float v; [Differentiable] float get() { return v * v; } }

// A type can say by hand how its derivatives are put together.
struct Change : IDifferentiable
{
    typealias Differential = Change;
    [DerivativeMember(Change.v)] float v;
    no_diff int added;
    [Differentiable] static Change dzero() { return { 0, 0 }; }
    [Differentiable] static Change dadd(Change a, Change b) { return { a.v + b.v, a.added + b.added + 1 }; }
}
struct Counted : IDifferentiable
{
    typealias Differential = Change;
    [DerivativeMember(Change.v)] float v;
    [Differentiable] static Change dzero() { return Change.dzero(); }
    [Differentiable] static Change dadd(Change a, Change b) { return Change.dadd(a, b); }
}

[Differentiable] float scaled(Value a) { return a.v * a.v * a.scale; }
[Differentiable] float named(Named a) { return a.v * a.v * a.scale + a.v; }
[Differentiable] Value made(float x) { Value a = {}; a.scale = detach(x); a.v = x * x; return a; }
[Differentiable] float through(float x) { Value a = made(x); return a.v * 2 + a.scale; }
[Differentiable] float counts(int n, float x) { if (n > 2) return x * x; return x; }
[Differentiable] float chooses(Kind kind, float x) { return kind == Kind.Squared ? x * x : x; }
[Differentiable] float holds<T : IHeld>(T a) { return a.get(); }
[Differentiable] int next(int a) { return -a; }
[Differentiable] float mixed(int a, float x) { int b = a * 2 + 1; return b * x + next(a) * x * x; }
[Differentiable] float twice(Counted c) { Counted d = c; return c.v * d.v; }

void main()
{
    Value value = {};
    value.scale = 5;
    value.v = 3;
    var a = diffPair(value);
    bwd_diff(scaled)(a, 1.0);
    printf("%f\n", a.d.v);
    Named other = {};
    other.scale = 5;
    other.v = 3;
    var b = diffPair(other);
    bwd_diff(named)(b, 1.0);
    printf("%f\n", b.d.v);
    var x = diffPair(3.0);
    bwd_diff(through)(x, 1.0);
    printf("%f %f\n", x.d, fwd_diff(through)(diffPair(3.0, 1.0)).d);

    x = diffPair(2.0);
    var n = diffPair(3);
    bwd_diff(counts)(n, x, 1.0);
    printf("%f\n", x.d);
    x = diffPair(2.0);
    var kind = diffPair(Kind.Squared);
    bwd_diff(chooses)(kind, x, 1.0);
    printf("%f\n", x.d);
    x = diffPair(2.0);
    bwd_diff(mixed)(n, x, 1.0);
    printf("%f %f\n", x.d, fwd_diff(mixed)(n, diffPair(2.0, 1.0)).d);
    Held held = { 3 };
    var h = diffPair(held);
    bwd_diff(holds<Held>)(h, 1.0);
    printf("%f\n", h.d.v);
    Counted counted = { 4 };
    var c = diffPair(counted);
    bwd_diff(twice)(c, 1.0);
    printf("%f %f\n", c.d.v, fwd_diff(twice)(diffPair(counted, Change(1, 0))).d);
    let sum = Counted.dadd({ 1.5, 2 }, Counted.dadd({ 2.5, 3 }, Counted.dzero()));
    printf("%f %d\n", sum.v, sum.added);
    Apart apart = { 1, 10 };
    printf("%f\n", apart.a + apart.b);
}
