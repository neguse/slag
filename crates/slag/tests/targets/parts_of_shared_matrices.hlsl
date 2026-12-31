groupshared float2x3 sums_0;

struct Tuple_0
{
    uint value0_0;
    float value1_0;
    int2 value2_0;
};

groupshared Tuple_0 found_0;

struct Held_0
{
    float3 columns_0[2L];
    float3 rows_0[2L];
    int2 pair_0;
};

RWStructuredBuffer<Held_0> held_0 : register(u0);

RWStructuredBuffer<float> given_0 : register(u1);

void count_0(out uint n_0)
{
    n_0 = 3U;
}

[shader("compute")]
[numthreads(4, 1, 1)]
void main(uint i_0 : SV_GroupIndex)
{
    switch(i_0)
    {
    case 0U:
        {
            held_0[int(0)].columns_0[int(0)].y = given_0[int(0)];
            float _S1 = given_0[1L];
            held_0[int(0)].rows_0[int(0)].y = given_0[int(0)];
            held_0[int(0)].rows_0[1L].z = _S1;
            sums_0[int(0)].x = given_0[int(0)];
            found_0.value0_0 = 1U;
            uint _S2;
            count_0(_S2);
            held_0[int(0)].pair_0.x = int(_S2);
            break;
        }
    case 1U:
        {
            float2 _S3 = float2(held_0[int(0)].columns_0[0U].x, held_0[int(0)].columns_0[1U].y) + given_0[1L];
            held_0[int(0)].columns_0[int(0)].x = _S3.x;
            held_0[int(0)].columns_0[1L].y = _S3.y;
            held_0[int(0)].rows_0[int(0)].z = given_0[1L];
            float _S4 = given_0[1L];
            sums_0[int(0)].y = _S4;
            sums_0[1L].z = _S4;
            float _S5 = given_0[int(0)];
            found_0.value2_0 = int2(1L, 2L);
            found_0.value1_0 = _S5;
            uint _S6;
            count_0(_S6);
            held_0[int(0)].pair_0.y = int(_S6);
            break;
        }
    default:
        {
            break;
        }
    }
    GroupMemoryBarrierWithGroupSync();
    uint _S7 = i_0 + 1U;
    float2x3 _S8 = sums_0;
    held_0[_S7].rows_0[0U] = _S8[0U];
    held_0[_S7].rows_0[1U] = _S8[1U];
    held_0[_S7].pair_0 = found_0.value2_0 + int(found_0.value0_0) + int(found_0.value1_0);
}
