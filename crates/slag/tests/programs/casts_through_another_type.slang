// A cast goes through the one type that its value can become and that its own type is made from.
enum Small : uint8_t { Low, High = 200 }
enum Long : int64_t { Near, Far = 0x100000000 }
struct One { int a; }
struct Made { int a; __init(int x) { a = x + 1; } }
struct OfFlag { int a; __init(bool x) { a = x ? 3 : 4; } }
struct OfLong { int a; __init(int64_t x) { a = int(x >> 32) + 10; } }

void main()
{
    // A longer vector fills the matrix that has one element more, and that one is cut.
    float3 v = { 1.5, 2.5, 3.5 };
    float4 w = { 1.5, 2.5, 3.5, 4.5 };
    float1x1 single = float1x1(v);
    float1x2 row = (float1x2)v;
    float1x3 long = (float1x3)w;
    float2x1 column = float2x1(w);
    int1x2 whole = (int1x2)int3(1, 2, 3);
    printf("%f %f %f %f %f %f\n", single[0][0], row[0][0], row[0][1], long[0][0], long[0][1], long[0][2]);
    printf("%f %f %d %d\n", column[0][0], column[1][0], whole[0][0], whole[0][1]);
    float3x3 m = { 1, 2, 3, 4, 5, 6, 7, 8, 9 };
    float2x3 n = { 1, 2, 3, 4, 5, 6 };
    float4 a = (float4)m;
    float4 b = float4(n);
    printf("%f %f %f %f %f %f %f %f\n", a.x, a.y, a.z, a.w, b.x, b.y, b.z, b.w);
    row_major float3x3 rows = m;
    column_major float3x3 columns = m;
    printf("%f %f %f %f\n", ((float4)rows).y, ((float4)rows).z, ((float4)columns).y, ((float4)columns).z);

    Small s = Small.High;
    Long l = Long.Far;
    printf("%d %d %d %d %d\n", One(s).a, Made(s).a, ((One)l).a, OfFlag(l).a, OfLong(l).a);

    int i = 5;
    Optional<int> there = i;
    Optional<int> absent = none;
    Optional<One> x = Optional<One>(i);
    Optional<One> y = (Optional<One>)there;
    Optional<One> z = (Optional<One>)absent;
    printf("%d %d %d\n", x.value.a, y.value.a, int(z.hasValue));
}
