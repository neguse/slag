// Threads write different parts of the same values, so each of them writes only its own part.

struct Held
{
    float2x3 columns;
    row_major float2x3 rows;
    int2 pair;
}

RWStructuredBuffer<Held> held;
RWStructuredBuffer<float> given;
groupshared float2x3 sums;
groupshared Tuple<uint, float, int2> found;

void count(out uint n) { n = 3; }

[shader("compute")]
[numthreads(4, 1, 1)]
void main(uint i : SV_GroupIndex)
{
    switch (i)
    {
    case 0:
        held[0].columns._m01 = given[0];
        held[0].rows._m01_m12 = float2(given[0], given[1]);
        sums._11 = given[0];
        found._0 = 1;
        count(held[0].pair.x);
        break;
    case 1:
        held[0].columns._m00_m11 += given[1];
        held[0].rows._m00_m02.y = given[1];
        sums._12_23 = given[1];
        found._2_1 = makeTuple(int2(1, 2), given[0]);
        count(held[0].pair.y);
        break;
    }
    GroupMemoryBarrierWithGroupSync();
    held[i + 1].rows = sums;
    held[i + 1].pair = found._2 + int(found._0) + int(found._1);
}
