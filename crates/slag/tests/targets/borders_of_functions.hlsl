struct Part_0
{
    float2x3 pair_0[2L];
    float2x3 turned_0;
    int n_0;
};

struct Whole_0
{
    Part_0 base_0;
    float2x3 rows_0[2L];
    float2x3 columns_0[2L];
    int3 more_0;
};

struct Part
{
    row_major float2x3 pair_1[2L];
    column_major float2x3 turned_1;
    int n_1;
};

struct Whole
{
    Part base_1;
    row_major float2x3 rows_1[2L];
    column_major float2x3 columns_1[2L];
    int3 more_1;
};

typedef float2x3 Array_0[2L];

typedef row_major float2x3 Array_1[2L];

export
float2x3 one(float2x3 a_0, float2x3 b_0, row_major inout float2x3 c_0, column_major inout float2x3 d_0)
{
    c_0[1L] = a_0[int(0)];
    d_0[1L].z = d_0[1L].z + b_0[int(0)].y;
    return a_0 + d_0;
}

export
int3 plain(int3 a_1, inout int2 b_1)
{
    b_1.x = b_1.x + a_1.y;
    return a_1.zyx + b_1.xyx;
}

Whole_0 change_0(Whole_0 a_2, inout Whole_0 b_2, out Part_0 c_1, int i_0)
{
    float2x3 a_3[2L] = a_2.base_0.pair_0;
    float2x3 a_4[2L] = a_2.rows_0;
    float2x3 a_5 = a_2.columns_0[0U];
    float2x3 a_6 = a_2.columns_0[1U];
    c_1 = b_2.base_0;
    b_2.rows_0[i_0][int(0)] = a_6[i_0];
    b_2.columns_0[i_0][1L][i_0] = a_4[i_0][1L].z;
    float2x3 _S1[2L] = { a_5, a_6 };
    b_2.base_0.pair_0 = _S1;
    float2x3 a_7 = b_2.rows_0[i_0];
    a_3[i_0][int(0)].y = 7.0f;
    Whole_0 _S2 = { { a_3, a_7, a_2.base_0.n_0 }, a_4, { a_5, a_6 }, a_2.more_0 };
    return _S2;
}

export
Whole change(Whole a_8, inout Whole b_3, out Part c_2, int i_1)
{
    Whole_0 _S3 = { { { a_8.base_1.pair_1[0U], a_8.base_1.pair_1[1U] }, a_8.base_1.turned_1, a_8.base_1.n_1 }, { a_8.rows_1[0U], a_8.rows_1[1U] }, { a_8.columns_1[0U], a_8.columns_1[1U] }, a_8.more_1 };
    Whole_0 b_4 = { { { b_3.base_1.pair_1[0U], b_3.base_1.pair_1[1U] }, b_3.base_1.turned_1, b_3.base_1.n_1 }, { b_3.rows_1[0U], b_3.rows_1[1U] }, { b_3.columns_1[0U], b_3.columns_1[1U] }, b_3.more_1 };
    Part_0 c_3;
    Whole_0 _S4 = change_0(_S3, b_4, c_3, i_1);
    b_3.base_1.pair_1[0U] = b_4.base_0.pair_0[0U];
    b_3.base_1.pair_1[1U] = b_4.base_0.pair_0[1U];
    b_3.base_1.turned_1 = b_4.base_0.turned_0;
    b_3.base_1.n_1 = b_4.base_0.n_0;
    b_3.rows_1[0U] = b_4.rows_0[0U];
    b_3.rows_1[1U] = b_4.rows_0[1U];
    b_3.columns_1[0U] = b_4.columns_0[0U];
    b_3.columns_1[1U] = b_4.columns_0[1U];
    b_3.more_1 = b_4.more_0;
    c_2.pair_1[0U] = c_3.pair_0[0U];
    c_2.pair_1[1U] = c_3.pair_0[1U];
    c_2.turned_1 = c_3.turned_0;
    c_2.n_1 = c_3.n_0;
    Whole _S5;
    _S5.base_1.pair_1[0U] = _S4.base_0.pair_0[0U];
    _S5.base_1.pair_1[1U] = _S4.base_0.pair_0[1U];
    _S5.base_1.turned_1 = _S4.base_0.turned_0;
    _S5.base_1.n_1 = _S4.base_0.n_0;
    _S5.rows_1[0U] = _S4.rows_0[0U];
    _S5.rows_1[1U] = _S4.rows_0[1U];
    _S5.columns_1[0U] = _S4.columns_0[0U];
    _S5.columns_1[1U] = _S4.columns_0[1U];
    _S5.more_1 = _S4.more_0;
    return _S5;
}

Array_0 lists_0(float2x3 a_9[2L], inout float2x3 b_5[2L], int i_2)
{
    float2x3 _S6[2L] = b_5;
    float2x3 r_0[2L] = { _S6[0U], _S6[1U] };
    b_5[i_2] = a_9[1L];
    float2x3 _S7 = a_9[i_2];
    r_0[i_2][1L] = _S7[int(0)];
    return r_0;
}

export
Array_1 lists(row_major float2x3 a_10[2L], inout column_major float2x3 b_6[2L], int i_3)
{
    float2x3 _S8[2L] = { a_10[0U], a_10[1U] };
    float2x3 b_7[2L] = { b_6[0U], b_6[1U] };
    float2x3 _S9[2L] = lists_0(_S8, b_7, i_3);
    b_6[0U] = b_7[0U];
    b_6[1U] = b_7[1U];
    row_major float2x3 _S10[2L];
    _S10[0U] = _S9[0U];
    _S10[1U] = _S9[1U];
    return _S10;
}
