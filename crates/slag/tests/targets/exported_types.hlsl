typedef int Array_0[4L];

struct Pair
{
    float a;
    float b;
};

struct Base
{
    int first;
};

struct Inner
{
    bool on;
    float3 at;
};

struct Outer_0
{
    Base base_0;
    int2 list_0[3L];
    Inner inner_0;
    float2x3 rows_0;
    float2x3 columns_0;
    half little_0;
};

struct Outer
{
    Base base;
    int2 list[3L];
    Inner inner;
    row_major float2x3 rows;
    row_major float2x3 columns;
    half little;
};

export
void nothing()
{
}

export
bool flags(bool a_0, bool3 b_0, inout bool c_0, out bool2 d_0)
{
    d_0 = b_0.zx;
    c_0 = !c_0;
    return a_0 && b_0.y;
}

export
half little(half a_1, half3 b_1, int16_t c_1, uint16_t2 d_1, inout uint16_t e_0)
{
    e_0 = e_0 + d_1.y;
    return a_1 + b_1.x + half(c_1) + half(d_1.x);
}

export
double large(double a_2, int64_t b_2, uint64_t2 c_2)
{
    return a_2 + double(b_2) + double(c_2.y);
}

export
float3x2 product(float2x3 a_3, float2x2 b_3, bool2x2 c_3)
{
    float3x2 _S1;
    if(c_3[1L].x)
    {
        _S1 = mul(transpose(a_3), b_3);
    }
    else
    {
        _S1 = transpose(a_3);
    }
    return _S1;
}

export
Array_0 lists(int a_4[4L], inout float2 b_4[2L], int i_0)
{
    int a_5[4L] = a_4;
    b_4[i_0] = b_4[int(1U - uint(i_0))] + float(a_5[i_0]);
    a_5[int(uint(i_0) + 1U)] = int(b_4[int(0)].y);
    return a_5;
}

export
float few(int kind_0, Pair pair_0, float one_0, int other_0)
{
    float _S2;
    if(kind_0 == 1L)
    {
        _S2 = pair_0.a - pair_0.b;
    }
    else
    {
        _S2 = one_0 + float(other_0);
    }
    return _S2;
}

export
int deep_inside_0(int x_0)
{
    return int(uint(x_0) + 1U);
}

export
int pick(int x_1)
{
    return int(uint(x_1) * 2U);
}

export
float pick(float x_2)
{
    return x_2 * 3.0f;
}

export
float pick(float2 x_3, float2 y_0, inout float z_0)
{
    z_0 = z_0 + 1.0f;
    return x_3.x + y_0.y;
}

Outer_0 change_0(Outer_0 a_6, inout Outer_0 b_5, out Inner c_4)
{
    int2 a_7 = a_6.list_0[0U];
    int2 a_8 = a_6.list_0[2U];
    c_4 = a_6.inner_0;
    b_5.little_0 = b_5.little_0 + a_6.little_0;
    b_5.rows_0[1L] = a_6.columns_0[int(0)];
    Outer_0 _S3 = { a_6.base_0, { a_7, b_5.list_0[2L], a_8 }, a_6.inner_0, a_6.rows_0, a_6.columns_0, a_6.little_0 };
    return _S3;
}

export
Outer change(Outer a_9, inout Outer b_6, out Inner c_5)
{
    Outer_0 _S4 = { a_9.base, a_9.list, a_9.inner, a_9.rows, a_9.columns, a_9.little };
    Outer_0 b_7 = { b_6.base, b_6.list, b_6.inner, b_6.rows, b_6.columns, b_6.little };
    Outer_0 _S5 = change_0(_S4, b_7, c_5);
    b_6.base = b_7.base_0;
    b_6.list = b_7.list_0;
    b_6.inner = b_7.inner_0;
    b_6.rows = b_7.rows_0;
    b_6.columns = b_7.columns_0;
    b_6.little = b_7.little_0;
    Outer _S6;
    _S6.base = _S5.base_0;
    _S6.list = _S5.list_0;
    _S6.inner = _S5.inner_0;
    _S6.rows = _S5.rows_0;
    _S6.columns = _S5.columns_0;
    _S6.little = _S5.little_0;
    return _S6;
}
