// `?:` with a vector chooses each component by itself. One component is one `bool` for everything else.
struct Light { float power; int lamps[2]; }

float2 pick(bool1 c, float2 a, float2 b) { return c ? a : b; }
float number(bool1 c) { return c ? 1.5 : 2.5; }
float1 single(bool1 c, float1 a, float1 b) { return c ? a : b; }
Light light(bool1 c, Light a, Light b) { return c ? a : b; }
int3 parts(bool3 c, int3 a, int3 b) { return c ? a : b; }
int3 scalars(bool3 c) { return c ? 1 : 2; }
vector<T, N> open<T, let N : int>(vector<bool, N> c, vector<T, N> a, vector<T, N> b) { return c ? a : b; }

void show(int3 v) { printf("%d %d %d\n", v.x, v.y, v.z); }

void main()
{
    let v = pick(bool1(true), float2(1, 2), float2(3, 4));
    let w = pick(bool1(false), float2(1, 2), float2(3, 4));
    printf("%.1f %.1f %.1f %.1f\n", v.x, v.y, w.x, w.y);
    printf("%.1f %.1f\n", number(bool1(true)), number(bool1(false)));
    printf("%.1f %.1f\n", single(bool1(true), 1.0, 2.0).x, single(bool1(false), 1.0, 2.0).x);
    Light a = { 1.0, { 2, 3 } };
    Light b = { 4.0, { 5, 6 } };
    let l = light(bool1(false), a, b);
    printf("%.1f %d\n", l.power, l.lamps[1]);
    show(parts(bool3(true, false, true), int3(1, 2, 3), int3(4, 5, 6)));
    show(scalars(bool3(false, true, false)));
    show(open<int, 3>(bool3(true, true, false), int3(1, 2, 3), int3(4, 5, 6)));
}
