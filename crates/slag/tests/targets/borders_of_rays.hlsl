RaytracingAccelerationStructure scene_0 : register(t0);

RWStructuredBuffer<float> results_0 : register(u0);

struct GlobalParams_0
{
    int2 k_0;
};

cbuffer globalParams_0 : register(b0)
{
    GlobalParams_0 globalParams_0;
}

struct Part_0
{
    float2x3 pair_0[2L];
    float2x3 turned_0;
    float n_0;
};

struct Payload_0
{
    float4 place_0;
    float2x3 one_0;
    float2x3 rows_0[2L];
    float2x3 columns_0[2L];
    Part_0 part_0;
};

struct Part_1
{
    row_major float2x3 pair_1[2L];
    column_major float2x3 turned_1;
    float n_1;
};

struct Payload_1
{
    float4 place_1;
    row_major float2x3 one_1;
    row_major float2x3 rows_1[2L];
    column_major float2x3 columns_1[2L];
    Part_1 part_1;
};

struct Hit_0
{
    column_major float2x2 turn_1;
    float2 at_0;
};

float sum_0(Payload_0 v_0)
{
    float _S1 = v_0.one_0[int(0)].y + 10.0f * v_0.rows_0[globalParams_0.k_0.x][globalParams_0.k_0.y].z + 100.0f * v_0.columns_0[globalParams_0.k_0.y][globalParams_0.k_0.x].y + 1000.0f * (v_0.part_0.pair_0[globalParams_0.k_0.y][1L].x + v_0.part_0.turned_0[globalParams_0.k_0.x].z);
    return _S1 + v_0.part_0.n_0;
}

void turn_0(inout float2x3 m_0, inout float2x3 list_0[2L])
{
    m_0[globalParams_0.k_0.x] = list_0[globalParams_0.k_0.y][globalParams_0.k_0.x].zyx;
    list_0[globalParams_0.k_0.y][1L][globalParams_0.k_0.x] = 70.0f;
}

[shader("raygeneration")]
void start()
{
    Payload_0 p_0 = (Payload_0)0;
    p_0.rows_0[globalParams_0.k_0.x] = float2x3(float3(1.0f, 2.0f, 3.0f), float3(4.0f, 5.0f, 6.0f));
    p_0.part_0.pair_0 = p_0.rows_0;
    p_0.part_0.n_0 = 5.0f;
    p_0.one_0[globalParams_0.k_0.x].y = 3.0f;
    p_0.rows_0[globalParams_0.k_0.y][int(0)] = float3(1.0f, 2.0f, 3.0f);
    int _S2 = globalParams_0.k_0.y;
    int _S3 = globalParams_0.k_0.x;
    p_0.columns_0[_S2][_S3].z = p_0.columns_0[_S2][_S3].z + 1.0f;
    int _S4 = globalParams_0.k_0.x;
    p_0.part_0.pair_0[1L][_S4].z = p_0.part_0.pair_0[1L][_S4].z * 2.0f;
    p_0.part_0.turned_0 = p_0.columns_0[globalParams_0.k_0.x];
    Payload_1 p_1;
    p_1.place_1 = p_0.place_0;
    p_1.one_1 = p_0.one_0;
    p_1.rows_1[0U] = p_0.rows_0[0U];
    p_1.rows_1[1U] = p_0.rows_0[1U];
    p_1.columns_1[0U] = p_0.columns_0[0U];
    p_1.columns_1[1U] = p_0.columns_0[1U];
    p_1.part_1.pair_1[0U] = p_0.part_0.pair_0[0U];
    p_1.part_1.pair_1[1U] = p_0.part_0.pair_0[1U];
    p_1.part_1.turned_1 = p_0.part_0.turned_0;
    p_1.part_1.n_1 = p_0.part_0.n_0;
    RayDesc _S5 = { (float3)0.0f, 0.0f, (float3)1.0f, 10.0f };
    TraceRay(scene_0, 0U, 255U, 0U, 0U, 0U, _S5, p_1);
    p_0.place_0 = p_1.place_1;
    p_0.one_0 = p_1.one_1;
    p_0.rows_0[0U] = p_1.rows_1[0U];
    p_0.rows_0[1U] = p_1.rows_1[1U];
    p_0.columns_0[0U] = p_1.columns_1[0U];
    p_0.columns_0[1U] = p_1.columns_1[1U];
    p_0.part_0.pair_0[0U] = p_1.part_1.pair_1[0U];
    p_0.part_0.pair_0[1U] = p_1.part_1.pair_1[1U];
    p_0.part_0.turned_0 = p_1.part_1.turned_1;
    p_0.part_0.n_0 = p_1.part_1.n_1;
    results_0[int(0)] = sum_0(p_0);
    p_0.one_0[globalParams_0.k_0.x].y = 3.0f;
    p_0.rows_0[globalParams_0.k_0.y][int(0)] = float3(1.0f, 2.0f, 3.0f);
    int _S6 = globalParams_0.k_0.y;
    int _S7 = globalParams_0.k_0.x;
    p_0.columns_0[_S6][_S7].z = p_0.columns_0[_S6][_S7].z + 1.0f;
    int _S8 = globalParams_0.k_0.x;
    p_0.part_0.pair_0[1L][_S8].z = p_0.part_0.pair_0[1L][_S8].z * 2.0f;
    p_0.part_0.turned_0 = p_0.columns_0[globalParams_0.k_0.x];
    Payload_1 p_2;
    p_2.place_1 = p_0.place_0;
    p_2.one_1 = p_0.one_0;
    p_2.rows_1[0U] = p_0.rows_0[0U];
    p_2.rows_1[1U] = p_0.rows_0[1U];
    p_2.columns_1[0U] = p_0.columns_0[0U];
    p_2.columns_1[1U] = p_0.columns_0[1U];
    p_2.part_1.pair_1[0U] = p_0.part_0.pair_0[0U];
    p_2.part_1.pair_1[1U] = p_0.part_0.pair_0[1U];
    p_2.part_1.turned_1 = p_0.part_0.turned_0;
    p_2.part_1.n_1 = p_0.part_0.n_0;
    CallShader(3U, p_2);
    p_0.place_0 = p_2.place_1;
    p_0.one_0 = p_2.one_1;
    p_0.rows_0[0U] = p_2.rows_1[0U];
    p_0.rows_0[1U] = p_2.rows_1[1U];
    p_0.columns_0[0U] = p_2.columns_1[0U];
    p_0.columns_0[1U] = p_2.columns_1[1U];
    p_0.part_0.pair_0[0U] = p_2.part_1.pair_1[0U];
    p_0.part_0.pair_0[1U] = p_2.part_1.pair_1[1U];
    p_0.part_0.turned_0 = p_2.part_1.turned_1;
    p_0.part_0.n_0 = p_2.part_1.n_1;
    results_0[1L] = sum_0(p_0);
    Part_0 _S9 = p_0.part_0;
    Part_1 _S10;
    _S10.pair_1[0U] = _S9.pair_0[0U];
    _S10.pair_1[1U] = _S9.pair_0[1U];
    _S10.turned_1 = _S9.turned_0;
    _S10.n_1 = _S9.n_0;
    CallShader(4U, _S10);
    _S9.pair_0[0U] = _S10.pair_1[0U];
    _S9.pair_0[1U] = _S10.pair_1[1U];
    _S9.turned_0 = _S10.turned_1;
    _S9.n_0 = _S10.n_1;
    p_0.part_0 = _S9;
    results_0[2L] = sum_0(p_0);
}

[shader("closesthit")]
void hits(inout Payload_1 p_3, Hit_0 h_0)
{
    int _S11 = globalParams_0.k_0.x;
    float2x3 _S12 = p_3.one_1;
    _S12[_S11].y = 3.0f;
    p_3.one_1 = _S12;
    int _S13 = globalParams_0.k_0.y;
    float2x3 _S14 = p_3.rows_1[_S13];
    _S14[int(0)] = float3(1.0f, 2.0f, 3.0f);
    p_3.rows_1[_S13] = _S14;
    int _S15 = globalParams_0.k_0.y;
    int _S16 = globalParams_0.k_0.x;
    float2x3 _S17 = p_3.columns_1[_S15];
    float _S18 = _S17[_S16].z + 1.0f;
    float2x3 _S19 = p_3.columns_1[_S15];
    _S19[_S16].z = _S18;
    p_3.columns_1[_S15] = _S19;
    int _S20 = globalParams_0.k_0.x;
    float2x3 _S21 = p_3.part_1.pair_1[1L];
    float _S22 = _S21[_S20].z * 2.0f;
    float2x3 _S23 = p_3.part_1.pair_1[1L];
    _S23[_S20].z = _S22;
    p_3.part_1.pair_1[1L] = _S23;
    float2x3 _S24 = p_3.columns_1[globalParams_0.k_0.x];
    p_3.part_1.turned_1 = _S24;
    p_3.rows_1[globalParams_0.k_0.x] = (float2x3)h_0.turn_1[globalParams_0.k_0.y].x + (float2x3)h_0.at_0.y;
    float2x3 _S25 = p_3.columns_1[1U];
    p_3.part_1.pair_1[0U] = p_3.columns_1[0U];
    p_3.part_1.pair_1[1U] = _S25;
    RayDesc _S26 = { (float3)0.0f, 0.0f, (float3)1.0f, 10.0f };
    TraceRay(scene_0, 0U, 255U, 0U, 0U, 0U, _S26, p_3);
    int _S27 = globalParams_0.k_0.y;
    int _S28 = globalParams_0.k_0.x;
    Payload_0 _S29 = { p_3.place_1, p_3.one_1, { p_3.rows_1[0U], p_3.rows_1[1U] }, { p_3.columns_1[0U], p_3.columns_1[1U] }, { { p_3.part_1.pair_1[0U], p_3.part_1.pair_1[1U] }, p_3.part_1.turned_1, p_3.part_1.n_1 } };
    float _S30 = sum_0(_S29);
    float2x3 _S31 = p_3.one_1;
    _S31[_S27][_S28] = _S30;
    p_3.one_1 = _S31;
}

[shader("anyhit")]
void mayEnd(inout Payload_1 p_4, Hit_0 h_1)
{
    float2x3 _S32 = p_4.one_1;
    float2x3 _S33 = _S32;
    float2x3 _S34[2L] = { p_4.columns_1[0U], p_4.columns_1[1U] };
    turn_0(_S33, _S34);
    p_4.one_1 = _S33;
    float2x3 _S35[2L] = _S34;
    p_4.columns_1[0U] = _S35[0U];
    p_4.columns_1[1U] = _S35[1U];
    int which_0 = globalParams_0.k_0.x;
    int _S36 = globalParams_0.k_0.y;
    float2x3 _S37 = p_4.one_1;
    _S37[1L][_S36] = 50.0f;
    p_4.one_1 = _S37;
    if(which_0 == int(0))
    {
        IgnoreHit();
    }
    int _S38 = globalParams_0.k_0.x;
    int _S39 = globalParams_0.k_0.y;
    float2x3 _S40 = p_4.columns_1[_S38];
    _S40[int(0)][_S39] = 60.0f;
    p_4.columns_1[_S38] = _S40;
    float2x3 _S41 = p_4.columns_1[1U];
    p_4.rows_1[0U] = p_4.columns_1[0U];
    p_4.rows_1[1U] = _S41;
    if(globalParams_0.k_0.y == int(0))
    {
        AcceptHitAndEndSearch();
    }
    float2x3 _S42 = p_4.rows_1[1U];
    p_4.part_1.pair_1[0U] = p_4.rows_1[0U];
    p_4.part_1.pair_1[1U] = _S42;
}

[shader("miss")]
void misses(inout Payload_1 p_5)
{
    float4 own_0 = p_5.place_1;
    float2x3 _S43[2L] = { p_5.rows_1[0U], p_5.rows_1[1U] };
    float2x3 _S44[2L] = { p_5.columns_1[0U], p_5.columns_1[1U] };
    float2x3 own_1 = p_5.part_1.pair_1[0U];
    float2x3 _S45 = p_5.part_1.pair_1[1U];
    float own_2 = p_5.part_1.n_1;
    float2x3 own_3 = p_5.one_1;
    float2x3 own_4[2L] = _S43;
    float2x3 own_5[2L] = _S44;
    float2x3 own_6 = _S45;
    own_3[globalParams_0.k_0.x].y = 3.0f;
    own_4[globalParams_0.k_0.y][int(0)] = float3(1.0f, 2.0f, 3.0f);
    int _S46 = globalParams_0.k_0.y;
    int _S47 = globalParams_0.k_0.x;
    own_5[_S46][_S47].z = own_5[_S46][_S47].z + 1.0f;
    int _S48 = globalParams_0.k_0.x;
    own_6[_S48].z = own_6[_S48].z * 2.0f;
    float2x3 own_7 = own_5[globalParams_0.k_0.x];
    Payload_0 _S49 = { own_0, own_3, own_4, own_5, { { own_1, own_6 }, own_7, own_2 } };
    results_0[int(0)] = sum_0(_S49);
    float2x3 _S50 = own_6;
    p_5.part_1.pair_1[0U] = own_1;
    p_5.part_1.pair_1[1U] = _S50;
    p_5.part_1.turned_1 = own_7;
    p_5.part_1.n_1 = own_2;
    p_5.columns_1[globalParams_0.k_0.x] = own_4[globalParams_0.k_0.y];
}

[shader("callable")]
void answers(inout Part_1 p_6)
{
    int _S51 = globalParams_0.k_0.x;
    float2x3 _S52 = p_6.turned_1;
    p_6.pair_1[_S51] = _S52;
    int _S53 = globalParams_0.k_0.y;
    int _S54 = globalParams_0.k_0.x;
    float2x3 _S55 = p_6.turned_1;
    _S55[_S53][_S54] = 30.0f;
    p_6.turned_1 = _S55;
}

[shader("intersection")]
void cuts()
{
    float2x2 h_2 = (float2x2)0.0f;
    h_2[globalParams_0.k_0.x][globalParams_0.k_0.y] = 3.0f;
    h_2[1L].x = h_2[1L].x + 4.0f;
    Hit_0 _S56;
    _S56.turn_1 = h_2;
    _S56.at_0 = float2(0.0f, 2.0f);
    ReportHit(3.0f, 1U, _S56);
}
