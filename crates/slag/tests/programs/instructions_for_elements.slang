// Functions without a body that stand for the instructions with which upstream's module `functional` makes arrays, and for its conversions of numbers.

[__readNone] __intrinsic_op(BuiltinCast) To converted<To : __BuiltinScalarType, From : __BuiltinScalarType>(From value);
[__readNone] __intrinsic_op(BuiltinCast) vector<To, N> converted_all<To : __BuiltinScalarType, From : __BuiltinScalarType, let N : int>(vector<From, N> value);

__intrinsic_op(mapComposite) Array<U, N> each_with<T, U, F, let N : int>(Array<T, N> source, functype(F, T) -> U call, F first);
__intrinsic_op(mapComposite) Array<U, N> each_of<T, U, let N : int>(Array<T, N> source, functype(T) -> U call);
__intrinsic_op(generateComposite) Array<T, N> made_with<T, F, let N : int>(functype(F, int) -> T call, F first);
__intrinsic_op(generateComposite) Array<T, N> made<T, let N : int>(functype(int) -> T call);

struct Scale { float by; }
float scaled(Scale s, int x) { return s.by * x; }
int next(int x) { printf("next %d\n", x); return x + 1; }
float2 pair(float start, int k) { return float2(start, k); }
int square(int k) { return k * k; }

void main()
{
    printf("%d %d %f\n", converted<int>(2.75), int(converted<bool>(0.5)), converted<float>(true));
    int3 c = converted_all<int>(float3(1.5, -2.5, 3.0));
    printf("%d %d %d\n", c.x, c.y, c.z);

    int few[3] = { 1, 2, 3 };
    Scale s = { 0.5 };
    float[3] a = each_with<int, float, Scale, 3>(few, scaled, s);
    printf("%f %f %f\n", a[0], a[1], a[2]);
    int[3] b = each_of<int, int, 3>(few, next);
    printf("%d %d %d\n", b[0], b[1], b[2]);
    float2[2] d = made_with<float2, float, 2>(pair, 7.5);
    printf("%f %f %f %f\n", d[0].x, d[0].y, d[1].x, d[1].y);
    int[4] e = made<int, 4>(square);
    printf("%d %d %d %d\n", e[0], e[1], e[2], e[3]);
}
