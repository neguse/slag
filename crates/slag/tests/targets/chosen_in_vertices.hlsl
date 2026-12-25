struct GlobalParams_0
{
    int which_0;
};

cbuffer globalParams_0 : register(b0)
{
    GlobalParams_0 globalParams_0;
}

struct Vertex_0
{
    float4 at_0 : SV_Position;
    float3 blobs_0_0_at_0 : BLOBS;
    float2 blobs_0_0_sizes_0[2L] : BLOBS1;
    float3 blobs_0_1_at_0 : BLOBS3;
    float2 blobs_0_1_sizes_0[2L] : BLOBS4;
    float3 blobs_1_0_at_0 : BLOBS6;
    float2 blobs_1_0_sizes_0[2L] : BLOBS7;
    float3 blobs_1_1_at_0 : BLOBS9;
    float2 blobs_1_1_sizes_0[2L] : BLOBS10;
};

struct Primitive_0
{
    nointerpolation uint2 marks_0[2L] : MARKS;
    float3 middle_0_at_0 : MIDDLE;
    float2 middle_0_sizes_0[2L] : MIDDLE1;
    float3 middle_1_at_0 : MIDDLE3;
    float2 middle_1_sizes_0[2L] : MIDDLE4;
};

static const float2 _S2[2L] = { (float2)0.0f, (float2)0.0f };

static const uint2 _S9[2L] = { uint2(1U, 2U), uint2(3U, 4U) };

static const float2 _S10[2L] = { (float2)7.0f, (float2)8.0f };

static const float2 _S11[2L] = { (float2)70.0f, (float2)80.0f };

[shader("mesh")]
[numthreads(3, 1, 1)]
[outputtopology("triangle")]
void builds(uint3 i_0 : SV_GroupThreadID, out vertices Vertex_0 vertices_0[3L], out primitives Primitive_0 primitives_0[1L], out indices uint3 indices_0[1L])
{
    uint i_1 = i_0.x;
    SetMeshOutputCounts(3U, 1U);
    indices_0[0U] = uint3(0U, 1U, 2U);
    float _S1 = float(i_1);
    Vertex_0 _S3 = { float4(_S1, 0.0f, 0.0f, 1.0f), (float3)0.0f, _S2, (float3)0.0f, _S2, (float3)0.0f, _S2, (float3)0.0f, _S2 };
    vertices_0[i_1] = _S3;
    uint _S4 = i_1 & 1U;
    int _S5 = globalParams_0.which_0;
    float2 _S6 = float2(10.0f, _S1);
    switch(_S4)
    {
    case 0U:
        {
            switch(uint(_S5))
            {
            case 0U:
                {
                    vertices_0[i_1].blobs_0_0_at_0.yz = _S6;
                    break;
                }
            case 1U:
                {
                    vertices_0[i_1].blobs_0_1_at_0.yz = _S6;
                    break;
                }
            default:
                {
                    break;
                }
            }
            break;
        }
    case 1U:
        {
            switch(uint(_S5))
            {
            case 0U:
                {
                    vertices_0[i_1].blobs_1_0_at_0.yz = _S6;
                    break;
                }
            case 1U:
                {
                    vertices_0[i_1].blobs_1_1_at_0.yz = _S6;
                    break;
                }
            default:
                {
                    break;
                }
            }
            break;
        }
    default:
        {
            break;
        }
    }
    float2 _S7 = float2(20.0f, _S1);
    switch(uint(globalParams_0.which_0))
    {
    case 0U:
        {
            vertices_0[i_1].blobs_0_1_sizes_0[_S4] = _S7;
            break;
        }
    case 1U:
        {
            vertices_0[i_1].blobs_1_1_sizes_0[_S4] = _S7;
            break;
        }
    default:
        {
            break;
        }
    }
    float2 _S8[2L] = { float2(33.0f, 34.0f), float2(35.0f, _S1) };
    switch(uint(globalParams_0.which_0))
    {
    case 0U:
        {
            vertices_0[i_1].blobs_1_0_at_0 = float3(30.0f, 31.0f, 32.0f);
            vertices_0[i_1].blobs_1_0_sizes_0 = _S8;
            break;
        }
    case 1U:
        {
            vertices_0[i_1].blobs_1_1_at_0 = float3(30.0f, 31.0f, 32.0f);
            vertices_0[i_1].blobs_1_1_sizes_0 = _S8;
            break;
        }
    default:
        {
            break;
        }
    }
    if(i_1 == 0U)
    {
        primitives_0[0U].marks_0 = _S9;
        primitives_0[0U].marks_0[globalParams_0.which_0].y = 5U;
        primitives_0[0U].middle_0_at_0 = (float3)6.0f;
        primitives_0[0U].middle_0_sizes_0 = _S10;
        primitives_0[0U].middle_1_at_0 = (float3)60.0f;
        primitives_0[0U].middle_1_sizes_0 = _S11;
        switch(uint(1L - globalParams_0.which_0))
        {
        case 0U:
            {
                primitives_0[0U].middle_0_sizes_0[1L] = (float2)9.0f;
                break;
            }
        case 1U:
            {
                primitives_0[0U].middle_1_sizes_0[1L] = (float2)9.0f;
                break;
            }
        default:
            {
                break;
            }
        }
    }
}
