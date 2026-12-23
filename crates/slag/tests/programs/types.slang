enum E { A, B }
struct P { int8_t a; float b; double c; }
struct Q { uint2 lo; uint2 hi; uint2 more; }
struct K { uint8_t x; }
struct N { uint8_t a; K k; float f; }
int classify<T>()
{
    int mask = 0;
    if (__isBool<T>()) mask |= 1;
    if (__isInt<T>()) mask |= 2;
    if (__isFloatingPoint<T>()) mask |= 4;
    if (__isHalf<T>()) mask |= 8;
    if (__isFloat<T>()) mask |= 16;
    if (__isDouble<T>()) mask |= 32;
    if (__isUnsignedInt<T>()) mask |= 64;
    if (__isSignedInt<T>()) mask |= 128;
    if (__isVector<T>()) mask |= 256;
    if (__isCoopFloat<T>()) mask |= 512;
    return mask;
}
T pi<T : __BuiltinFloatingPointType>() { return T.getPi(); }
void main()
{
    printf("%d %d %d %d\n", classify<bool>(), classify<int>(), classify<float>(), classify<half>());
    printf("%d %d %d %d\n", classify<uint8_t>(), classify<double>(), classify<float1>(), classify<float3x3>());
    printf("%d %d %d\n", classify<E>(), classify<P>(), classify<uint64_t4>());
    printf("%d %d %d\n", (int)__type_equals<int, int32_t>(), (int)__type_equals<int, float>(), (int)__type_equals(1.0f, 2.0f));
    printf("%d %d %d %d %d\n", __naturalStrideOf<float3>(), __naturalStrideOf<P>(), __naturalStrideOf<bool>(), __naturalStrideOf<half3x3>(), __naturalStrideOf<float[5]>());
    printf("%d %d %d %d %d\n", __naturalAlignmentOf<float3>(), __naturalAlignmentOf<P>(), __naturalAlignmentOf<float4>(), __naturalAlignmentOf<half3>(), __naturalAlignmentOf<float[5]>());
    printf("%f %f\n", pi<float>(), (float)pi<double>());
    P p = { 5, 1.5, 2.25 };
    Q q = reinterpret<Q>(p);
    printf("%u %u %u %u %u %u\n", q.lo.x & 0xff, q.lo.y, q.hi.x, q.hi.y, q.more.x, q.more.y);
    P r = reinterpret<P>(q);
    printf("%d %f %f\n", (int)r.a, r.b, (float)r.c);
    row_major float2x3 m = { 1, 2, 3, 4, 5, 6 };
    float a[6] = reinterpret<float[6]>(m);
    printf("%f %f %f %f %f %f\n", a[0], a[1], a[2], a[3], a[4], a[5]);
    row_major float2x3 mm = reinterpret<row_major float2x3>(a);
    printf("%f %f %f\n", mm[0][1], mm[0][2], mm[1][0]);
    N n = { 1, { 2 }, 3.0 };
    uint2 nn = reinterpret<uint2>(n);
    printf("%u %u\n", nn.x & 0xffff, nn.y);
    printf("%d\n", reinterpret<int>(int64_t(0x100000007LL)));
    printf("%d %d\n", getStringHash("aaa"), getStringHash("hello world"));
    printf("%d %d\n", (int)__realCast<float>(1.7), __intCast<int>(uint8_t(200)));
    int x = 1;
    
    Optional<int> o = select(pi<float>() > 3, 7, none);
    Optional<int> o2 = select(pi<float>() > 3, none, 7);
    printf("%d %d\n", o.hasValue ? o.value : -1, (int)o2.hasValue);
    int arr[3] = { 4, 5, 6 };
    int cursor = arr.makeCursor();
    int sum = 0;
    for (int i = 0; i < 5; i++)
    {
        let e = arr.readAndMoveNext(cursor);
        if (e.hasValue) sum = sum * 10 + e.value;
    }
    printf("%d %d\n", sum, cursor);
    printf("%d %d\n", (int)bool.maxValue, (int)bool.minValue);
    int cast = __slang_noop_cast<int>(sum);
    printf("%d %d\n", cast, __default<int>());
}
