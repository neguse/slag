// targets: hlsl-6.6 dxil-6.6
// Matrices in both orders that go to exported functions and back.
struct Part
{
    float2x3 pair[2];
    column_major float2x3 turned;
    int n;
};
struct Whole : Part
{
    row_major float2x3 rows[2];
    column_major float2x3 columns[2];
    int3 more;
};

export float2x3 one(float2x3 a, column_major float2x3 b, inout row_major float2x3 c, inout column_major float2x3 d)
{
    c[1] = a[0];
    d[1][2] += b[0][1];
    return a + d;
}

export Whole change(Whole a, inout Whole b, out Part c, int i)
{
    c = b;
    b.rows[i][0] = a.columns[1][i];
    b.columns[i][1][i] = a.rows[i][1][2];
    b.pair = a.columns;
    a.turned = b.rows[i];
    a.pair[i][0][1] = 7;
    return a;
}

export float2x3[2] lists(row_major float2x3 a[2], inout column_major float2x3 b[2], int i)
{
    float2x3 r[2] = b;
    b[i] = a[1];
    r[i][1] = a[i][0];
    return r;
}

// It has no matrix that others see in memory.
export int3 plain(int3 a, inout int2 b)
{
    b.x += a.y;
    return a.zyx + b.xyx;
}
