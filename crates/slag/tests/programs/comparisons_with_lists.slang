// A list that is compared with a vector or a matrix gets the type of the other side, and each element has an answer of its own.

void show(bool4 b) { printf("%d %d %d %d\n", int(b.x), int(b.y), int(b.z), int(b.w)); }

bool4 equal(float4 v, float4 w) { return { v } == w; }
bool4 unequal(float4 v, float4 w) { return v != { w }; }
bool4 less(float4 v, float x) { return v < { x, 1, 2, 3 }; }
bool4 less_or_equal(float4 v, float x) { return { x } <= v; }
bool4 greater(float4 v, float2 w) { return v > { w, 2 }; }
bool4 none(int4 v) { return v == {}; }
bool2x2 at_least(float2x2 m) { return m >= { { 1, 2 }, { 3, 4 } }; }
bool2 generic<T : __BuiltinArithmeticType>(vector<T, 2> v, T x) { return v < { x, x }; }
bool one(float x) { return x == { 2 }; }

void main()
{
    show(equal(float4(1, 2, 3, 4), float4(1, 0, 3, 0)));
    show(unequal(float4(1, 2, 3, 4), float4(1, 0, 3, 0)));
    show(less(float4(1, 1, 1, 1), 1));
    show(less_or_equal(float4(1, 2, 3, 4), 3));
    show(greater(float4(1, 2, 3, 0), float2(0, 2)));
    show(none(int4(0, 1, 0, 2)));

    bool2x2 m = at_least(float2x2(0, 2, 5, 3));
    show(bool4(m[0], m[1]));
    bool2 g = generic(float2(1, 0), 1.0);
    printf("%d %d %d %d\n", int(g.x), int(g.y), int(one(1)), int(one(2)));
}
