// What the messages about operators recommend: each of these gives an operator a meaning that it did not have.
struct Meter { float v; }
struct Box<T> { T v; }
struct Outer
{
    struct Inner { float v; }
}
namespace units {
struct Second { float v; }
}
enum Kind { First, Second, Third }

Meter operator+(Meter a, Meter b) { return { a.v + b.v }; }
Meter operator+(Meter a, float b) { return { a.v + b }; }
bool operator==(Meter a, Meter b) { return a.v == b.v; }
bool operator<(Meter a, int b) { return a.v < b; }
bool operator&&(Meter a, Meter b) { return a.v != 0 && b.v != 0; }
Meter operator+=(inout Meter a, int b) { a.v += b; return a; }
__prefix Meter operator-(Meter a) { return { -a.v }; }
__prefix bool operator!(Meter a) { return a.v == 0; }
__prefix Meter operator++(inout Meter a) { a.v += 1; return a; }
__postfix Meter operator++(inout Meter a) { Meter old = a; a.v += 1; return old; }
units.Second operator+(units.Second a, units.Second b) { return { a.v + b.v }; }
Outer.Inner operator+(Outer.Inner a, Outer.Inner b) { return { a.v + b.v }; }
Box<float> operator+(Box<float> a, Box<int> b) { return { a.v + b.v }; }
Box<T> operator+<T : IArithmetic>(Box<T> a, Box<T> b) { return Box<T>(a.v + b.v); }

T add<T>(T a, T b) where T : IArithmetic { return a + b; }
T one<T>(T a) where T : IArithmetic { return a + T(1); }
bool less<T>(T a, T b) where T : IComparable { return a < b; }
T common<T>(T a, T b) where T : ILogical { return a & b; }
T moved<T>(T a, T b) where T : __BuiltinIntegerType { return a << b; }
T next<T>(T a) where T : __BuiltinArithmeticType { a++; return a; }
vector<T, 3> adds<T>(vector<T, 3> a, vector<T, 3> b) where T : __BuiltinArithmeticType { return a + b; }
vector<bool, 3> same<T>(vector<T, 3> a, vector<T, 3> b) where T : __BuiltinType { return a == b; }
vector<bool, 3> lesser<T>(vector<T, 3> a, vector<T, 3> b) where T : __BuiltinArithmeticType { return a < b; }
vector<T, 3> commons<T>(vector<T, 3> a, vector<T, 3> b) where T : __BuiltinLogicalType { return a & b; }
vector<T, 3> moves<T>(vector<T, 3> a, vector<T, 3> b) where T : __BuiltinIntegerType { return a << b; }

interface IShape : IComparable
{
    associatedtype Size : IArithmetic;
    Size size();
    bool same(This other) { return this == other; }
    Size twice() { return size() + size(); }
}
struct Square : IShape
{
    typealias Size = float;
    float v;
    float size() { return v; }
    bool equals(This b) { return v == b.v; }
    bool lessThan(This b) { return v < b.v; }
    bool lessThanOrEquals(This b) { return v <= b.v; }
}
T.Size thrice<T : IShape>(T a) where T.Size : IArithmetic { return a.size() + a.size() + a.size(); }
int count() { return 4; }

void main()
{
    Meter a = { 1 }, b = { 2 };
    printf("%f %f %d %d %d\n", (a + b).v, (b + 1).v, int(a == b), int(a < 2), int(a && b));
    printf("%f %d %f %f\n", (-a).v, int(!a), (a++).v, (++a).v);
    a += 4;
    units.Second s = { 1.5 };
    Outer.Inner i = { 2.5 };
    Box<float> x = { 0.5 };
    printf("%f %f %f %f %f\n", a.v, (s + s).v, (i + i).v, (x + x).v, (x + Box<int>(3)).v);

    printf("%d %d %d %d %d %d\n", add(1, 2), one(6), int(less(1, 2)), common(3, 6), moved(1, 3), next(4));
    int3 low = 1, high = 2;
    printf("%d %d %d ", adds(low, high).x, int(same(low, high).x), int(lesser(low, high).x));
    printf("%d %d\n", commons(low, int3(3)).x, moves(low, high).x);
    Square q = { 1.5 };
    printf("%d %f %f\n", int(q.same(q)), q.twice(), thrice(q));

    Kind kind = Kind.First;
    kind = Kind(int(kind) + 1);
    Optional<int> maybe = 5;
    let parts = makeTuple(1, 2.0);
    let sum = maybe.hasValue ? maybe.value + 1 : 0;
    printf("%d %d %f %d\n", int(kind), sum, parts._0 + parts._1, count() + 1);
    let grid = int2x3(1, 2, 3, 4, 5, 6);
    let turned = int3x2(1, 2, 3, 4, 5, 6);
    let product = mul(grid, turned);
    printf("%d %d %d %d\n", mul(grid, high).y, mul(int2(1, 2), grid).x, product[0][0], product[1][1]);
    printf("%f %d %d\n", (float2(1, 2) + float3(3, 4, 5).xy).y, int(all(low < high)), int(any(low == high)));
}
