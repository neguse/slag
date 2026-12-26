// A field whose type has no derivative has no room for one, so a derivative that is stored there would be lost.
struct Record { float kept; int count; }
struct Point : IDifferentiable { float x; no_diff float label; Record record; }
float square(float x) { return x * x; }
[Differentiable] void give(out float to, float x) { to = x; }

[Differentiable]
float lost(float x)
{
    Record r;
    r.kept = x;
    Point p;
    p.x = x;
    p.label = x;
    p.record.kept = x;
    give(r.kept, x);
    give(p.x, x);
    // Without a derivative there is nothing to lose.
    r.kept = detach(x);
    r.kept = 1;
    r.count = 2;
    return r.kept + p.x;
}
struct Base { float a; }
struct Derived : Base, IDifferentiable { float b; }
struct Known : IDifferentiable { float a; }
struct Heir : Known { float b; }
[Differentiable]
float inherited(float x)
{
    Heir h;
    h.a = x;
    h.b = x;
    return h.a;
}
