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

groupshared Payload_0 shared_0;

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

groupshared Payload_1 payload_0;

struct GlobalParams_0
{
    int2 k_0;
};

cbuffer globalParams_0 : register(b0)
{
    GlobalParams_0 globalParams_0;
}

groupshared Payload_1 shared_1;

static const float2x3 _S1[2L] = { (float2x3)0.0f, (float2x3)0.0f };

static const float2x3 _S2[2L] = { (float2x3)0.0f, (float2x3)0.0f };

struct Vertex_0
{
    float4 at_0 : SV_Position;
    row_major float2x3 one_2 : ONE;
    row_major float2x3 rows_2[2L] : ROWS;
    row_major float2x3 part_pair_0[2L] : PART;
    column_major float2x3 part_turned_0 : PART4;
    float part_n_0 : PART7;
};

struct Primitive_0
{
    column_major float2x3 columns_2[2L] : COLUMNS;
};

Payload_0 filled_0()
{
    float2x3 p_0 = (float2x3)0.0f;
    float2x3 p_1[2L] = _S1;
    float2x3 p_2[2L] = _S2;
    p_0 = float2x3(float3(21.0f, 22.0f, 23.0f), float3(24.0f, 25.0f, 26.0f));
    p_0[globalParams_0.k_0.x].y = 3.0f;
    p_1[globalParams_0.k_0.x] = float2x3(float3(1.0f, 2.0f, 3.0f), float3(4.0f, 5.0f, 6.0f));
    float2x3 _S3[2L] = p_1;
    float2x3 _S4[2L] = { _S3[0U], _S3[1U] };
    p_2 = _S4;
    p_2[globalParams_0.k_0.y][1L][globalParams_0.k_0.x] = 40.0f;
    float2x3 _S5[2L] = p_2;
    Payload_0 _S6 = { (float4)0.0f, p_0, p_1, p_2, { { _S5[0U], _S5[1U] }, p_0, 9.0f } };
    return _S6;
}

[shader("amplification")]
[numthreads(1, 1, 1)]
void sendsOwn()
{
    Payload_0 p_3 = filled_0();
    payload_0.place_1 = p_3.place_0;
    payload_0.one_1 = p_3.one_0;
    payload_0.rows_1[0U] = p_3.rows_0[0U];
    payload_0.rows_1[1U] = p_3.rows_0[1U];
    payload_0.columns_1[0U] = p_3.columns_0[0U];
    payload_0.columns_1[1U] = p_3.columns_0[1U];
    payload_0.part_1.pair_1[0U] = p_3.part_0.pair_0[0U];
    payload_0.part_1.pair_1[1U] = p_3.part_0.pair_0[1U];
    payload_0.part_1.turned_1 = p_3.part_0.turned_0;
    payload_0.part_1.n_1 = p_3.part_0.n_0;
    DispatchMesh(1U, 2U, 1U, payload_0);
}

[shader("amplification")]
[numthreads(1, 1, 1)]
void sendsShared()
{
    shared_0 = filled_0();
    int _S7 = globalParams_0.k_0.x;
    shared_0.one_0[_S7].y = shared_0.one_0[_S7].y + 3.0f;
    shared_0.rows_0[globalParams_0.k_0.x][globalParams_0.k_0.y] = float3(7.0f, 8.0f, 9.0f);
    shared_0.part_0.pair_0[globalParams_0.k_0.y][1L][globalParams_0.k_0.x] = 4.0f;
    GroupMemoryBarrierWithGroupSync();
    shared_1.place_1 = shared_0.place_0;
    shared_1.one_1 = shared_0.one_0;
    shared_1.rows_1[0U] = shared_0.rows_0[0U];
    shared_1.rows_1[1U] = shared_0.rows_0[1U];
    shared_1.columns_1[0U] = shared_0.columns_0[0U];
    shared_1.columns_1[1U] = shared_0.columns_0[1U];
    shared_1.part_1.pair_1[0U] = shared_0.part_0.pair_0[0U];
    shared_1.part_1.pair_1[1U] = shared_0.part_0.pair_0[1U];
    shared_1.part_1.turned_1 = shared_0.part_0.turned_0;
    shared_1.part_1.n_1 = shared_0.part_0.n_0;
    DispatchMesh(1U, 1U, 3U, shared_1);
}

[shader("mesh")]
[numthreads(1, 1, 1)]
[outputtopology("triangle")]
void draws(out vertices Vertex_0 v_0[3L], out primitives Primitive_0 q_0[2L], out indices uint3 t_0[2L], in payload Payload_1 p_4)
{
    SetMeshOutputCounts(3U, 2U);
    t_0[0U] = uint3(0U, 1U, 2U);
    t_0[1U] = uint3(2U, 1U, 0U);
    uint i_0 = 0U;
    for(;;)
    {
        if(!(i_0 < 2U))
        {
            break;
        }
        float2x3 own_0[2L] = _S1;
        float2x3 _S8 = p_4.columns_1[0U];
        float2x3 _S9 = p_4.columns_1[1U];
        float2x3 _S10[2L] = { p_4.part_1.pair_1[0U], p_4.part_1.pair_1[1U] };
        own_0 = _S10;
        float2x3 _S11 = p_4.rows_1[globalParams_0.k_0.y];
        own_0[globalParams_0.k_0.x][globalParams_0.k_0.y].y = _S11[globalParams_0.k_0.x].z + float(i_0);
        float2x3 _S12[2L] = own_0;
        Vertex_0 _S13 = { p_4.place_1, p_4.one_1, { _S8, _S9 }, { _S12[0U], _S12[1U] }, p_4.part_1.turned_1, p_4.part_1.n_1 };
        v_0[i_0] = _S13;
        i_0 = i_0 + 1U;
    }
    v_0[2U].at_0 = (float4)1.0f;
    v_0[2U].one_2 = p_4.part_1.turned_1;
    v_0[2U].rows_2[0U] = p_4.rows_1[0U];
    v_0[2U].rows_2[1U] = p_4.rows_1[1U];
    float2x3 _S14 = p_4.columns_1[globalParams_0.k_0.x];
    v_0[2U].part_pair_0[int(0)] = _S14;
    v_0[2U].part_pair_0[1L] = p_4.one_1;
    v_0[2U].part_turned_0 = p_4.part_1.pair_1[globalParams_0.k_0.y];
    v_0[2U].part_n_0 = _S14[globalParams_0.k_0.y].z;
    float2x3 _S15 = p_4.part_1.pair_1[1U];
    q_0[0U].columns_2[0U] = p_4.part_1.pair_1[0U];
    q_0[0U].columns_2[1U] = _S15;
    Primitive_0 _S16 = { { p_4.rows_1[0U], p_4.rows_1[1U] } };
    q_0[1U] = _S16;
}
