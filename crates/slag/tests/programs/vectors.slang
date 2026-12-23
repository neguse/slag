// Vectors and matrices: parts, constructors, operators.
void show(float2x3 m) { printf("%g %g %g / %g %g %g\n", m[0].x, m[0].y, m[0].z, m[1].x, m[1].y, m[1].z); }
void main()
{
    float4 v = float4(1, 2, 3, 4);
    float3 w = v.zyx;
    printf("%g %g %g\n", w.x, w.y, w.z);
    v.xw = v.wx;
    v.yz += 10;
    printf("%g %g %g %g\n", v.r, v.g, v.b, v.a);
    v[2] = 0.5;
    printf("%g\n", v[2]);
    float4 joined = float4(float2(1, 2), 3, 4);
    printf("%g %g\n", dot(joined, float4(1)), length(float2(3, 4)));
    int3 i = int3(1, -2, 3) * 2 + 1;
    printf("%d %d %d\n", i.x, i.y, i.z);
    bool3 above = i > 0;
    printf("%d %d\n", int(any(above)), int(all(above)));
    float2x3 m = float2x3(1, 2, 3, 4, 5, 6);
    show(m);
    show(m * 2 + 1);
    m[1] = float3(7, 8, 9);
    m._m00 = -1;
    m._12_23 = float2(20, 30);
    show(m);
    float3x2 t = transpose(m);
    printf("%g %g\n", t[2][0], t[2][1]);
    float2 r = mul(m, float3(1, 0, 2));
    printf("%g %g\n", r.x, r.y);
    float2x2 p = mul(m, t);
    printf("%g %g %g %g\n", p[0][0], p[0][1], p[1][0], p[1][1]);
    int4 splat = {1};
    int4 rest = {1, 2, 3};
    printf("%d %d %d %d\n", splat.y, splat.w, rest.z, rest.w);
}
