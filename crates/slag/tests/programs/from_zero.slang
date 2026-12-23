// A zero becomes a struct in two ways: 'T(0)' gives it to a constructor or to the first field, and '(T)0' gives nothing to any field.

struct Made
{
    int x;
    __init() { x = 5; }
    __init(int k) { x = k + 1; }
}
struct OnlyFrom { int x; __init(int k) { x = k + 1; } }
struct Plain { int x; int y; }
struct Defaults { int x = 4; int y = 3; }
struct Outer { Made made; int x = 4; }
struct Vectors { float3 v; int y = 3; }
struct Deep { Vectors v; int x = 9; }
struct Half { private int x = 7; int y = 3; int get() { return x; } }
enum Kind { One = 1, Two }
struct Kinds { Kind kind; int x = 2; }
struct Pair<T> { T a; T b; }
struct Shelf { Outer outer; int y; }

void main()
{
    printf("%d %d\n", Made(0).x, OnlyFrom(0).x);
    let plain = Plain(0);
    let zero = (Plain)0;
    printf("%d %d %d %d\n", plain.x, plain.y, zero.x, zero.y);
    let first = Defaults(0);
    let none = (Defaults)0;
    printf("%d %d %d %d\n", first.x, first.y, none.x, none.y);
    let a = Outer(0);
    let b = (Outer)0;
    printf("%d %d %d %d\n", a.made.x, a.x, b.made.x, b.x);
    let c = Deep(0);
    let d = (Deep)0;
    printf("%g %d %d %d %d\n", c.v.v.z, c.v.y, c.x, d.v.y, d.x);
    let e = Half(0);
    let f = (Half)0;
    printf("%d %d %d %d\n", e.get(), e.y, f.get(), f.y);
    let g = Kinds(0);
    printf("%d %d\n", int(g.kind), g.x);
    printf("%d %g\n", Pair<int>(0).b, ((Pair<float>)0).a);

    // An empty list calls the constructors of the fields, however deep they are.
    Outer h = {};
    Shelf i = {};
    Shelf[2] j = {};
    printf("%d %d %d %d\n", h.made.x, i.outer.made.x, i.outer.x, j[1].outer.made.x);
}
