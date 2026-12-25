struct GlobalParams_0
{
    float4 planes_0[5L];
};

cbuffer globalParams_0 : register(b0)
{
    GlobalParams_0 globalParams_0;
}

struct Cut_0
{
    float4 at_1 : SV_Position;
    float planes_0_0 : SV_ClipDistance;
    float planes_1_0 : SV_ClipDistance1;
    float planes_2_0 : SV_ClipDistance2;
    float planes_3_0 : SV_ClipDistance3;
    float planes_4_0 : SV_ClipDistance4;
};

struct Cut_1
{
    float4 at_2 : SV_Position;
    float planes_0_1 : SV_ClipDistance;
    float planes_1_1 : SV_ClipDistance1;
    float planes_2_1 : SV_ClipDistance2;
    float planes_3_1 : SV_ClipDistance3;
    float planes_4_1 : SV_ClipDistance4;
};

struct Cut_2
{
    float4 at_3 : SV_Position;
    float planes_0_2 : SV_ClipDistance;
    float planes_1_2 : SV_ClipDistance1;
    float planes_2_2 : SV_ClipDistance2;
    float planes_3_2 : SV_ClipDistance3;
    float planes_4_2 : SV_ClipDistance4;
};

Cut_0 cuts(float4 at_0 : POSITION)
{
    float v_0[5L];
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < 5L))
        {
            break;
        }
        v_0[i_0] = dot(at_0, globalParams_0.planes_0[uint(i_0)]);
        i_0 = i_0 + 1L;
    }
    float _S1[5L] = v_0;
    Cut_0 _S2 = { at_0, _S1[0U], _S1[1U], _S1[2U], _S1[3U], _S1[4U] };
    return _S2;
}

[shader("mesh")]
[numthreads(3, 1, 1)]
[outputtopology("triangle")]
void builds(uint3 i_1 : SV_GroupThreadID, out vertices Cut_1 vertices_0[3L], out indices uint3 indices_0[1L])
{
    uint i_2 = i_1.x;
    SetMeshOutputCounts(3U, 1U);
    vertices_0[i_2].at_2 = globalParams_0.planes_0[i_2];
    int k_0 = int(0);
    for(;;)
    {
        if(!(k_0 < 5L))
        {
            break;
        }
        float _S3 = dot(globalParams_0.planes_0[i_2], globalParams_0.planes_0[uint(k_0)]);
        switch(uint(k_0))
        {
        case 0U:
            {
                vertices_0[i_2].planes_0_1 = _S3;
                break;
            }
        case 1U:
            {
                vertices_0[i_2].planes_1_1 = _S3;
                break;
            }
        case 2U:
            {
                vertices_0[i_2].planes_2_1 = _S3;
                break;
            }
        case 3U:
            {
                vertices_0[i_2].planes_3_1 = _S3;
                break;
            }
        case 4U:
            {
                vertices_0[i_2].planes_4_1 = _S3;
                break;
            }
        default:
            {
                break;
            }
        }
        k_0 = k_0 + 1L;
    }
    indices_0[0U] = uint3(0U, 1U, 2U);
}

float4 colors(Cut_2 v_1, nointerpolation uint which_0 : WHICH) : SV_Target
{
    float _S4[5L] = { v_1.planes_0_2, v_1.planes_1_2, v_1.planes_2_2, v_1.planes_3_2, v_1.planes_4_2 };
    return (float4)(_S4[which_0] * v_1.planes_4_2);
}
