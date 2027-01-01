// A part that nobody gives is made from its fields, whatever constructors stand in extensions.
// Where the program makes a value of the type itself, they run.
struct Point { int a; int b = 9; }
extension Point { __init(int x = 7) { a = x + 50; } }
struct Holds { int w = 4; Point v; }
struct Pair { Point v[2]; }
struct Box<T> { T v; }
struct Below : Point { int w = 4; }
struct Made { Point v; __init() { } }
struct Above : Point { int w = 4; __init() { } }
// It makes no difference whether the constructor is generic, or stands in the struct then.
struct Free { int a = 8; int b = 9; __init<let N : int = 3>() { a = N; } }
struct HoldsFree { Free v; }
// A list that fits no constructor gives the fields one after the other.
struct Plain { int a; int b = 9; }
extension Plain { __init(Point p) { a = p.a; } }
struct Line { Plain from; Plain to; }
// What a struct promises about itself comes before what an extension adds, and it is all that generic code knows.
struct Sure : IDefaultInitializable { int a; int b = 9; }
extension Sure { __init(int x = 7) { a = x + 50; } }
struct Known : IDefaultInitializable { int a = 8; int b = 9; __init(int x = 7) { a = x + 50; } }
struct HoldsSure : IDefaultInitializable { Sure v; Point p; }
struct HoldsAny<T : IDefaultInitializable> { T v; }
T make<T : IDefaultInitializable>() { T t; return t; }
T call<T : IDefaultInitializable>() { return T(); }

void main()
{
    Point a;
    Point b = {};
    Point c[2] = { {}, { 1 } };
    printf("%d %d %d %d\n", a.a, b.a, c[0].a, c[1].a);
    Holds d = {};
    Holds e[2] = { { 1 } };
    Holds f = { 1, 2, 3 };
    printf("%d %d %d %d %d %d\n", d.v.a, d.v.b, e[0].v.a, e[1].v.a, f.v.a, f.v.b);
    Point g[2] = {};
    Tuple<int, Point> h = {};
    Pair i = {};
    Box<Point> j = {};
    printf("%d %d %d %d %d %d\n", g[1].a, g[1].b, h._1.b, i.v[1].a, i.v[1].b, j.v.b);
    Below k = {};
    Made l;
    Above m;
    printf("%d %d %d %d\n", k.a, k.b, l.v.a, m.a);
    Free n = {};
    HoldsFree o = {};
    printf("%d %d %d\n", n.a, o.v.a, o.v.b);
    Line p = { 1, 2, 3, 4 };
    Plain q = { 5, 6 };
    Plain r = { b };
    printf("%d %d %d %d %d\n", p.from.b, p.to.a, q.a, q.b, r.a);
    Sure s;
    Sure t = {};
    HoldsSure u;
    printf("%d %d %d %d %d %d\n", s.a, t.a, Sure().a, Sure(1).a, u.v.a, u.p.a);
    HoldsAny<Known> v = {};
    printf("%d %d %d %d\n", make<Sure>().b, make<Known>().a, call<Known>().a, v.v.a);
}
