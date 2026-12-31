// `unorm` and `snorm` say how a format holds a number, and change nothing about its parts.
float third(unorm float4 v) { return v[2]; }
T same<T>(unorm T x) { return x; }
void raise(inout float x) { x += 1; }
void lower(inout snorm float2 x) { x -= 1; }

void main()
{
    unorm float3 v = { 0.25, 0.5, 0.75 };
    v[1] = 1;
    v.x += 0.5;
    v[2] *= 2;
    snorm float2x2 m = { 1, 2, 3, 4 };
    m[1][0] = 5;
    m._m01 += 1;
    m[0] += 1;
    int i = 2;
    printf("%f %f %f %f\n", v[0], v.y, v[i], third(float4(v, 0)));
    printf("%f %f %f %f\n", m[0][0], m[0][1], m._21, m[1].y);
    unorm float s = 1;
    float t = s++;
    raise(s);
    float2 u = 4;
    lower(u);
    unorm float2 w = 4;
    lower(w);
    --w;
    printf("%f %f %f %f %f\n", t, s, u.x, w.y, same(s) + same(2.0));
    printf("%d %d\n", any(u && w), any(u || w));
}
