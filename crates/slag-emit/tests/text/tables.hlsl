RWStructuredBuffer<int> out_0 : register(u0);

static const int table_0[2L][3L] = { { 1L, 2L, 3L }, { 4L, 5L, 6L } };

[shader("compute")]
[numthreads(4, 1, 1)]
void main_cs(uint groupIndex_0 : SV_GroupIndex)
{
    out_0[groupIndex_0 % 4U] = table_0[groupIndex_0 % 2U][groupIndex_0 % 3U];
}
