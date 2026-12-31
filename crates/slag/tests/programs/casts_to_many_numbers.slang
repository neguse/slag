// A cast to a vector or a matrix repeats what its element type is made of, and a matrix takes a vector as its first row.
struct Mark { int x; }
extension float { __init(Mark m) { this = m.x + 0.5; } }
extension<T : __BuiltinIntegerType> T { __init(Mark m) { this = T(m.x * 2); } }

vector<T, 2> pair<T : __BuiltinIntegerType>(Mark m) { return vector<T, 2>(m); }

void main()
{
    Mark m = { 3 };
    float2 a = float2(m);
    float2x2 b = (float2x2)m;
    float1 c = float1(m);
    printf("%.1f %.1f %.1f %.1f\n", a.y, b[0][1], b[1][0], c.x);
    uint3 d = (uint3)m;
    printf("%d %d %d\n", d.z, pair<int16_t>(m).y, pair<int64_t>(m).x);
    float3 e = float3(BFloat16(2));
    half2x3 f = half2x3(FloatE4M3(4));
    printf("%.1f %.1f\n", e.z, f[1][2]);

    float3x2 g = float3x2(float2(1, 2));
    int2x3 h = (int2x3)float3(3.5, 4.5, 5.5);
    half4x4 i = half4x4(int4(6, 7, 8, 9));
    printf("%.1f %.1f %.1f %.1f %.1f\n", g[0].x, g[0].y, g[1].x, g[1].y, g[2].y);
    printf("%d %d %d %d\n", h[0].x, h[0].y, h[0].z, h[1].z);
    printf("%.1f %.1f %.1f\n", i[0].x, i[0].w, i[3].w);
}
