// targets: hlsl-6.6 dxil-6.6
// Other code finds a function by its name and by the types of what it takes and gives.

struct Base { int first; }
struct Inner { bool on; float3 at; }
struct Outer : Base { int2 list[3]; Inner inner; row_major float2x3 rows; float2x3 columns; float16_t little; }
struct Pair<T> { T a; T b; }
struct Empty {}
enum class Kind { A, B }

export void nothing() {}

export bool flags(bool a, bool3 b, inout bool c, out bool2 d)
{
    d = b.zx;
    c = !c;
    return a && b.y;
}

export float16_t little(float16_t a, vector<float16_t, 3> b, int16_t c, vector<uint16_t, 2> d, inout uint16_t e)
{
    e += d.y;
    return a + b.x + float16_t(c) + float16_t(d.x);
}

export double large(double a, int64_t b, vector<uint64_t, 2> c) { return a + double(b) + double(c.y); }

export float3x2 product(float2x3 a, row_major float2x2 b, bool2x2 c)
{
    return c[1][0] ? mul(transpose(a), b) : transpose(a);
}

export Outer change(Outer a, inout Outer b, out Inner c)
{
    c = a.inner;
    b.little += a.little;
    b.rows[1] = a.columns[0];
    a.list[1] = b.list[2];
    return a;
}

export int[4] lists(int a[4], inout float2 b[2], int i)
{
    b[i] = b[1 - i] + a[i];
    a[i + 1] = int(b[0].y);
    return a;
}

export float few(Kind kind, Pair<float> pair, Empty empty, float1 one, vector<int, 1> other)
{
    return kind == Kind.B ? pair.a - pair.b : one.x + other.x;
}

namespace deep { export int inside(int x) { return x + 1; } }

// Functions with one name differ in what they take.
export int pick(int x) { return x * 2; }
export float pick(float x) { return x * 3; }
export float pick(float2 x, float2 y, inout float z) { z += 1; return x.x + y.y; }
