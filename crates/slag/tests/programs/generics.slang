// Generic functions and types, interfaces with associated types, extensions.
interface IShape
{
    associatedtype Unit : IArithmetic;
    static const int corners;
    Unit area();
    int doubled() { return corners * 2; }
}
struct Square : IShape
{
    typealias Unit = float;
    static const int corners = 4;
    float side;
    float area() { return side * side; }
}
struct Cells : IShape
{
    typealias Unit = int;
    static const int corners = 6;
    int n;
    int area() { return n; }
    override int doubled() { return -1; }
}
S.Unit both<S : IShape>(S a, S b) { return a.area() + b.area(); }
T pick<T>(bool first, T a, T b) { return first ? a : b; }
int sum<let N : int>(int values[N])
{
    int s = 0;
    for (int i = 0; i < N; i++) s += values[i];
    return s;
}
struct Pair<A, B = int>
{
    A a;
    B b;
    Pair<B, A> swapped() { Pair<B, A> p; p.a = b; p.b = a; return p; }
}
extension<T : IShape> T { int cornersTwice() { return T.corners * 2; } }
extension int { int squared() { return this * this; } }
struct Ring<T, let N : int> where T : IArithmetic
{
    T items[N];
    T total() { T t = T(0); for (int i = 0; i < N; i++) t = t + items[i]; return t; }
}
matrix<T, N, M> scaled<T : __BuiltinFloatingPointType, let N : int, let M : int>(matrix<T, N, M> m, T by) { return m * by; }
namespace Near
{
    int pick<let N : int, let M : int>(int a[N]) { return 1; }
    namespace Nearer { int pick<let N : int, let M : int>(int a[N]) { return 2; } int use() { int a[3]; return pick<3, 4>(a); } }
}
int sizes<each T, each U>() { return countof(T) * 10 + countof(U); }
int tagged<let N : int, each T>() { return N * 10 + countof(T); }
struct Start : IDefaultInitializable { int n = 6; }
// The function that asks for the most goes first.
interface IBase { }
interface IDerived : IBase { }
struct Base : IBase { }
struct Derived : IDerived { }
int asks<T>(T t) { return 1; }
int asks<T : IBase>(T t) { return 2; }
int asks<T : IDerived>(T t) { return 3; }
T fresh<T : IDefaultInitializable>() { return T(); }
int corners<T : IShape>() { return T.corners; }
void main()
{
    Square s = { 3 };
    Cells c = { 5 };
    printf("%g %d\n", both(s, s), both(c, c));
    printf("%d %d %d %d\n", s.doubled(), c.doubled(), s.cornersTwice(), c.cornersTwice());
    printf("%d %g\n", pick(true, 1, 2), pick(false, 1.5, 2.5));
    int v[3] = { 1, 2, 3 };
    printf("%d %d\n", sum(v), (5).squared());
    Pair<float> p = { 1.5, 2 };
    printf("%d %g\n", p.swapped().a, p.swapped().b);
    Ring<float, 2> r = { { 0.25, 0.5 } };
    printf("%g\n", r.total());
    printf("%d %d\n", sizes<int, float>(), sizes<int, int, float, float>());
    printf("%g %d\n", scaled(float2x2(1, 2, 3, 4), 2.0f)[1][0], Near.Nearer.use());
    printf("%d %d %d\n", tagged<3>(), tagged<3, int, float>(), fresh<Start>().n);
    Base base;
    Derived derived;
    printf("%d %d %d\n", asks(1), asks(base), asks(derived));
    // A function may calculate the value of a constant that belongs to a function.
    static const int known = corners<Square>() + corners<Cells>();
    printf("%d\n", known);
}
