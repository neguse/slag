// `unorm` and `snorm` say how a format holds a number, and change nothing about its parts.
float third(unorm float4 v) { return v[2]; }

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
}
