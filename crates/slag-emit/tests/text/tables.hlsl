RWStructuredBuffer<int> out_0 : register(u0);

ByteAddressBuffer ids_0 : register(t0);

static const int table_0[2L][3L] = { { 1L, 2L, 3L }, { 4L, 5L, 6L } };

[shader("compute")]
[numthreads(4, 1, 1)]
void main_cs()
{
    uint _S1 = ids_0.Load(0U);
    out_0[_S1 % 4U] = table_0[_S1 % 2U][_S1 % 3U];
}
