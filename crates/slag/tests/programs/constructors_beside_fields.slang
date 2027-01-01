// What the fields of a struct give comes before the generic constructors that stand in it.
// The constructors in an extension of the struct come before the fields, unless they need other arguments or convert them.
struct Own
{
    int a = 3;
    int b = 4;
    __init<T : IFloat>(T x) { a = 8; }
    __init<let N : int = 6>() { a = N; }
}
struct Zero { int a; int b; __init<T : IFloat>(T x) { a = 8; b = 9; } }
struct Box<T> { int a = 3; T b; __init<U : IFloat>(U x) { a = 8; b = {}; } }
struct Other { int a = 3; int b; }
extension Other { __init(float2 x) { a = int(x.x); b = 1; } }
struct Free { int a = 3; }
extension Free { __init(int x = 5) { a = x; } }
// It makes no difference whether those of the extension are generic.
struct Made { int a = 3; int b = 4; }
extension Made
{
    __init<let N : int = 7>() { a = N; }
    __init<let N : int = 1>(int x) { a = x + 50; }
    __init<T : __BuiltinArithmeticType>(int x, T y) { a = x + 60; }
}
struct Wide<T> { int a = 3; T b; }
extension<T> Wide<T> { __init<let N : int = 7>() { a = N; b = {}; } }
extension Wide<float> { __init<let N : int = 8>(int x) { a = N; b = 1; } }
struct Exact { int a; int b; }
extension Exact { __init<let N : int = 7>(float x, int y) { a = N; } }
// An extension of all types has nothing to say where the fields are enough.
interface IThing { static void set(inout This v, int n); }
struct Every : IThing
{
    int a;
    int b;
    static void set(inout Every v, int n) { v.a = n; }
}
extension<T : IThing> T
{
    __init(int x, int y) { T.set(this, x + y + 50); }
    __init(int x, int y, int z) { T.set(this, x + y + z + 50); }
}
// The fields come before the constructor of the struct, which comes before the one of the extension, which comes before the fields.
struct Circle { int a = 3; __init<let N : int = 6>(int x) { a = N; } }
extension Circle { __init<let N : int = 7>(int x) { a = N; } }
// The fields of a base are a list of their own, for which the same holds.
struct Ground { int a; }
extension Ground { __init(int x) { a = x + 50; } }
struct House : Ground { int b; }
struct Tower : House { int c; }
// Nothing can take the place of the texture, so only the constructor is left.
struct Picture { int a = 3; Texture2D image; __init<let N : int = 6>() { a = N; } }

int sum(Other v) { return v.a + v.b; }

void main()
{
    Own a = Own();
    Own b = {};
    Own c = Own(1.5);
    printf("%d %d %d\n", a.a, b.a, c.a);
    printf("%d %d %d\n", Zero().b, Zero(1.5).b, Box<int>().a);
    printf("%d %d %d\n", sum(Other()), sum(Other(float2(7))), sum({}));
    Free e;
    Free f = {};
    printf("%d %d %d %d\n", e.a, f.a, Free().a, Free(2).a);
    printf("%d\n", Picture().a);
    Made g;
    Made h = {};
    Made i[2] = {};
    printf("%d %d %d %d\n", g.a, h.a, i[1].a, Made().a);
    Made j = { 1 };
    Made k = { 1, 2 };
    printf("%d %d %d %d %d\n", j.a, Made(1).a, k.a, Made(1, 2).a, Made(1, 2.5).a);
    Wide<int> l = {};
    Wide<float> m = { 1 };
    printf("%d %d %d\n", l.a, m.a, Wide<float>(1).a);
    printf("%d %d %d\n", Exact(1, 2).a, Exact(1.5, 2).a, Every(1, 2).a);
    Every n = { 1, 2 };
    Circle p = { 1 };
    printf("%d %d %d %d\n", n.a, Every(1, 2, 3).a, p.a, Circle(1).a);
    printf("%d %d\n", ((Made)1).a, ((Circle)1).a);
    House q = {};
    House r[2] = { { 1 }, {} };
    House s[2] = {};
    Tower u = { 1, 2, 3 };
    printf("%d %d %d %d\n", q.a, r[0].a, r[1].a, s[1].a);
    printf("%d %d %d\n", u.a, u.b, u.c);
}
