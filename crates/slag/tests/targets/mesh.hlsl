struct Task_0
{
    uint ids_0[4L];
    float size_0;
};

groupshared Task_0 task_0;

struct GlobalParams_0
{
    float4 view_0[4L];
};

cbuffer globalParams_0 : register(b0)
{
    GlobalParams_0 globalParams_0;
}

struct Corner_0
{
    float4 place_0 : SV_Position;
    float3 color_0 : COLOR;
};

struct Side_0
{
    uint id_1 : SV_PrimitiveID;
    bool hidden_0 : SV_CullPrimitive;
    nointerpolation float2 shade_0 : SHADE;
};

struct Corner_1
{
    float4 place_1 : SV_Position;
    float3 color_1 : COLOR;
};

static const Corner_1 _S3 = { float4(0.0f, 0.0f, 0.0f, 1.0f), (float3)1.0f };

static const Corner_1 _S4 = { float4(1.0f, 0.0f, 0.0f, 1.0f), (float3)0.0f };

[shader("amplification")]
[numthreads(1, 1, 1)]
void start(uint3 id_0 : SV_DispatchThreadID)
{
    uint i_0 = 0U;
    for(;;)
    {
        if(!(i_0 < 4U))
        {
            break;
        }
        task_0.ids_0[i_0] = id_0.x + i_0;
        i_0 = i_0 + 1U;
    }
    task_0.size_0 = 1.0f;
    DispatchMesh(4U, 1U, 1U, task_0);
}

[shader("mesh")]
[numthreads(4, 1, 1)]
[outputtopology("triangle")]
void triangles(uint i_1 : SV_GroupIndex, uint3 group_0 : SV_GroupID, out vertices Corner_0 corners_0[12L], out indices uint3 numbers_0[4L], out primitives Side_0 sides_0[4L], in payload Task_0 from_0)
{
    SetMeshOutputCounts(12U, 4U);
    uint k_0 = 0U;
    for(;;)
    {
        if(!(k_0 < 3U))
        {
            break;
        }
        Corner_0 _S1 = { mul(float4x4(globalParams_0.view_0[0U], globalParams_0.view_0[1U], globalParams_0.view_0[2U], globalParams_0.view_0[3U]), float4(float(i_1), float(k_0), from_0.size_0, 1.0f)), (float3)float(from_0.ids_0[i_1]) };
        corners_0[i_1 * 3U + k_0] = _S1;
        k_0 = k_0 + 1U;
    }
    numbers_0[i_1] = uint3(0U, 1U, 2U) + i_1 * 3U;
    Side_0 _S2 = { i_1, from_0.ids_0[i_1] == 0U, (float2)float(group_0.x) };
    sides_0[i_1] = _S2;
}

[shader("mesh")]
[numthreads(1, 1, 1)]
[outputtopology("line")]
void border(out vertices Corner_1 ends_0[2L], out indices uint2 numbers_1[1L])
{
    SetMeshOutputCounts(2U, 1U);
    ends_0[0U] = _S3;
    ends_0[1U] = _S4;
    numbers_1[0U] = uint2(0U, 1U);
}
