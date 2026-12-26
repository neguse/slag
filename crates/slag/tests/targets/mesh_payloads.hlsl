struct Visible_0
{
    uint count_0;
    uint ids_0[32L];
    bool full_0;
};

groupshared Visible_0 visible_0;

struct MeshPayload_0
{
    float2x3 data_0[2L];
};

groupshared MeshPayload_0 turns_0;

struct MeshPayload_1
{
    row_major float2x3 data_1[2L];
};

groupshared MeshPayload_1 turns_1;

struct Corner_0
{
    float4 place_0 : SV_Position;
};

void add_0(uint id_0)
{
    uint at_0;
    InterlockedAdd(visible_0.count_0, 1U, at_0);
    visible_0.ids_0[at_0] = id_0;
}

[shader("amplification")]
[numthreads(32, 1, 1)]
void sends(uint3 id_1 : SV_DispatchThreadID)
{
    uint id_2 = id_1.x;
    if((id_2 & 1U) != 0U)
    {
        add_0(id_2);
    }
    visible_0.full_0 = false;
    DispatchMesh(1U, 1U, 1U, visible_0);
}

[shader("compute")]
[numthreads(32, 1, 1)]
void counts(uint3 id_3 : SV_DispatchThreadID)
{
    add_0(id_3.x);
}

[shader("amplification")]
[numthreads(2, 1, 1)]
void turning(uint i_0 : SV_GroupIndex)
{
    turns_0.data_0[i_0] = float2x3(float3(1.0f, 2.0f, 3.0f), float3(4.0f, 5.0f, 6.0f)) * float(i_0);
    GroupMemoryBarrierWithGroupSync();
    turns_1.data_1[0U] = turns_0.data_0[0U];
    turns_1.data_1[1U] = turns_0.data_0[1U];
    DispatchMesh(1U, 1U, 1U, turns_1);
}

[shader("mesh")]
[numthreads(1, 1, 1)]
[outputtopology("triangle")]
void takes(out vertices Corner_0 corners_0[3L], out indices uint3 numbers_0[1L], in payload MeshPayload_1 from_0)
{
    SetMeshOutputCounts(3U, 1U);
    uint k_0 = 0U;
    for(;;)
    {
        if(!(k_0 < 3U))
        {
            break;
        }
        float2x3 _S1 = from_0.data_1[1L];
        float2x3 _S2 = from_0.data_1[int(0)];
        Corner_0 _S3 = { float4(_S1[int(0)][k_0], _S2[1L]) };
        corners_0[k_0] = _S3;
        k_0 = k_0 + 1U;
    }
    numbers_0[0U] = uint3(0U, 1U, 2U);
}
