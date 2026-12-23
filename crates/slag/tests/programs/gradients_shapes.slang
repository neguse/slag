// Values change their shape on the way: each line shows the value, the forward derivative and the reverse one.

struct Parts : IDifferentiable
{
    float a[2];
    float2x2 m;
}

[Differentiable]
float matrix_of_numbers(float x)
{
    float2x2 m = float2x2(x, 2*x, x*x, 1);
    return m[0][0]*3 + m[0][1]*5 + m[1][0]*7 + m[1][1];
}

[Differentiable]
float matrix_of_rows(float x)
{
    float2x2 m = float2x2(float2(x, 2*x), float2(x*x, 1));
    return dot(mul(m, float2(1, 2)), float2(3, x));
}

[Differentiable]
float wide_matrix(float x)
{
    float2x3 m = float2x3(x, 2, x*x, 3*x, x, 1);
    float3 v = mul(float2(x, 2), m);
    return v.x + 2*v.y + 3*v.z;
}

[Differentiable]
float first_three(float x)
{
    float4 v = float4(x, x*x, 3*x, 4);
    float3 w = float3(v.xyz);
    return w.x + 2*w.y + 5*w.z;
}

[Differentiable]
float first_one(float x)
{
    float4 v = float4(x*x, x, 3*x, 4);
    float w = v.x;
    return w * 3;
}

[Differentiable]
float part_of_matrix(float x)
{
    float4x4 m = float4x4(x, 2*x, x*x, 1, x, 3, 4*x, 5, x*x, 6*x, 7, x, 1, 2, 3, x);
    float3x3 n = (float3x3)m;
    return n[0][0] + 2*n[0][2] + 3*n[1][2] + 4*n[2][0] + 5*n[2][1];
}

[Differentiable]
float in_half(float x)
{
    half h = half(x) * half(2);
    return float(h * h);
}

[Differentiable]
float in_double(float x)
{
    double d = double(x) * 2;
    return float(d * d * d);
}

[Differentiable]
float filled_matrix(float x)
{
    float2x2 m = x * x;
    return m[0][0] + 2*m[1][1] + 3*m[0][1];
}

[Differentiable]
float written_swizzle(float x)
{
    float3 v = float3(x, 2*x, x*x);
    v.zx = v.xy * v.yy;
    return v.x + 2*v.y + 3*v.z;
}

[Differentiable]
float repeated_swizzle(float x)
{
    float2 v = float2(x, x*x);
    float4 w = v.xyxx;
    return dot(w, float4(1, 2, 3, 4));
}

[Differentiable]
float written_rows(float x)
{
    float2x2 m = float2x2(x, 1, 2, 3);
    m[1][0] = x*x;
    m[0] = m[1] * m[0][0];
    return m[0][0] + m[0][1]*2 + m[1][0]*3;
}

[Differentiable]
float product(float x)
{
    float2x3 a = float2x3(x, 2, x*x, 3*x, x, 1);
    float3x2 b = float3x2(1, x, x, 2, x*x, 3);
    float2x2 c = mul(a, b);
    return c[0][0] + 2*c[0][1] + 3*c[1][0] + 4*c[1][1];
}

[Differentiable]
float transposed(float x)
{
    float2x3 a = float2x3(x, 2, x*x, 3*x, x, 1);
    float3x2 t = transpose(a);
    return t[2][0] + 2*t[1][1] + 3*t[0][1];
}

[Differentiable]
float whole_determinant(float x)
{
    float3x3 a = float3x3(x, 2, 1, 3*x, x, 1, 4, x*x, 2);
    return determinant(a);
}

[Differentiable]
float chosen(float x)
{
    float3 v = x > 1 ? float3(x, x*x, 1) : float3(1, 2, x);
    bool3 b = bool3(true, false, true);
    float3 w = select(b, v, v * x);
    return w.x + 2*w.y + 3*w.z;
}

[Differentiable]
float nested_products(float x)
{
    float3 v = float3(x, 2, x*x);
    return dot(mul(v, float3x3(v, v * 2, v.zyx)), v);
}

[Differentiable]
float fields_of_a_copy(float x)
{
    Parts s;
    s.a[0] = x;
    s.a[1] = x * x;
    s.m = float2x2(x, 1, 2, x);
    Parts t = s;
    t.a[0] *= 2;
    return t.a[0] * s.a[1] + s.m[0][0] * t.m[1][1];
}

#define SHOW(f) \
    { \
        var p = diffPair(2.0f); \
        bwd_diff(f)(p, 1.0f); \
        printf("%f %f %f\n", f(2.0f), fwd_diff(f)(diffPair(2.0f, 1.0f)).d, p.d); \
    }

void main()
{
    SHOW(matrix_of_numbers);
    SHOW(matrix_of_rows);
    SHOW(wide_matrix);
    SHOW(first_three);
    SHOW(first_one);
    SHOW(part_of_matrix);
    SHOW(in_half);
    SHOW(in_double);
    SHOW(filled_matrix);
    SHOW(written_swizzle);
    SHOW(repeated_swizzle);
    SHOW(written_rows);
    SHOW(product);
    SHOW(transposed);
    SHOW(whole_determinant);
    SHOW(chosen);
    SHOW(nested_products);
    SHOW(fields_of_a_copy);
}
