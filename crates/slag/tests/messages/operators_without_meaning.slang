// An operator says which types it lacks, and what gives it a meaning for them.
struct Meter { float v; }
Meter operator+(Meter a, float b) { return { a.v + b }; }
struct Box<T> { T v; }
namespace units {
struct Second { float v; }
}
enum Kind { First, Second }
int count() { return 1; }

interface IShape
{
    associatedtype Size;
    Size size();
    bool same(This other) { return this == other; }
    bool larger(This other) { return other.size() < size(); }
}
T add<T>(T a, T b) { return a + b; }
T next<T : IArithmetic>(T a) { return a + 1; }
T.Size twice<T : IShape>(T a) { return a.size() + a.size(); }
vector<bool, 3> less<T>(vector<T, 3> a, vector<T, 3> b) { return a < b; }
Box<T> both<T>(Box<T> a, Box<T> b) { return a + b; }

void mixed(Meter m, units.Second s, IShape a, Kind kind, Optional<int> maybe, Tuple<int, int> two)
{
    let turned = 1 + m;
    let sum = m + m;
    let later = s + s;
    let earlier = s < s;
    let less = -s;
    let boxes = Box<float>(1) + Box<int>(2);
    let shapes = a + a;
    let after = kind++;
    let moved = 1 << kind;
    let held = maybe + 1;
    let parts = two + 1;
    let called = count + 1;
}
void numbers(float2x3 a, float3 b, float2 c, float list[2], int *p, Texture2D t)
{
    let product = a * b;
    let longer = b + c;
    let all = list * 2;
    let value = p * 2;
    let texel = t * 2;
    let filled = c + { 1, 2, 3 };
    let denied = !{ 1, 2 };
    let either = { 1, 2 } || {};
}
