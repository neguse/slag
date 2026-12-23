// Operators on types that are known only by their constraints.
bool sameFloats<T : __BuiltinFloatingPointType>(vector<T, 3> a, vector<T, 3> b) { return a == b; }
bool otherInts<T : __BuiltinIntegerType, let N : int>(vector<T, N> a, vector<T, N> b) { return a != b; }
vector<bool, 3> spread<T : __BuiltinFloatingPointType>(vector<T, 3> a, vector<T, 3> b) { return a == b; }
vector<bool, 3> each3<T : __BuiltinArithmeticType>(vector<T, 3> a, vector<T, 3> b) { return a == b; }
vector<bool, 3> less<T : __BuiltinArithmeticType>(vector<T, 3> a, vector<T, 3> b) { return a < b; }
vector<bool, 2> withOne<T : __BuiltinFloatingPointType>(vector<T, 2> a, T b) { return a == b; }
vector<T, 3> negated<T : __BuiltinArithmeticType>(vector<T, 3> a) { return -a; }
T sum<T : __BuiltinArithmeticType>(T a, T b) { return a * b + a / b - b; }
matrix<T, 2, 2> twice<T : __BuiltinArithmeticType>(matrix<T, 2, 2> m) { return m + m; }
T bits<T : __BuiltinLogicalType>(T a, T b) { return (a & b) | (a ^ b); }
vector<T, 3> masks<T : __BuiltinLogicalType>(vector<T, 3> a, vector<T, 3> b) { return ~(a & b) ^ b; }
vector<bool, 3> differ<T : __BuiltinLogicalType>(vector<T, 3> a, vector<T, 3> b) { return a != b; }
matrix<bool, 2, 2> cells<T : __BuiltinType>(matrix<T, 2, 2> a, matrix<T, 2, 2> b) { return a == b; }

void show(bool3 b) { printf("%d%d%d\n", int(b.x), int(b.y), int(b.z)); }

void main()
{
    printf("%d %d\n", int(sameFloats<float>(float3(1, 2, 3), float3(1, 2, 3))), int(sameFloats<double>(double3(1, 2, 3), double3(1, 2, 9))));
    printf("%d %d\n", int(otherInts(int4(1, 2, 3, 4), int4(1, 2, 3, 4))), int(otherInts(uint2(1, 2), uint2(3, 2))));
    show(spread<float>(float3(1, 2, 3), float3(1, 5, 3)));
    show(each3<int>(int3(1, 2, 3), int3(1, 5, 3)));
    show(less<float>(float3(1, 2, 3), float3(1, 5, 3)));
    bool2 one = withOne<float>(float2(4, 5), 5.0f);
    printf("%d%d\n", int(one.x), int(one.y));
    printf("%f %d\n", negated<float>(float3(1, 2, 3)).z, negated<int>(int3(1, 2, 3)).y);
    printf("%f %d\n", sum<float>(3, 2), sum<int>(7, 2));
    printf("%f %d\n", twice<float>(float2x2(1, 2, 3, 4))[1][0], twice<int>(int2x2(1, 2, 3, 4))[1][1]);
    printf("%d %d %d\n", bits<int>(12, 10), int(bits<bool>(true, false)), int(bits<bool>(false, false)));
    int3 m = masks<int>(int3(1, 2, 3), int3(3, 3, 3));
    printf("%d %d %d\n", m.x, m.y, m.z);
    show(differ<bool>(bool3(true, false, true), bool3(true, true, false)));
    bool2x2 c = cells<float>(float2x2(1, 2, 3, 4), float2x2(1, 2, 0, 4));
    printf("%d%d%d%d\n", int(c[0][0]), int(c[0][1]), int(c[1][0]), int(c[1][1]));
}
