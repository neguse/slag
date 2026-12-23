// The host decides how many threads a group has.

enum Rows : uint { Few = 2, Many = 8 }

[[vk::constant_id(0)]] const int columns = 4;
[[vk::constant_id(1)]] const Rows rows = Rows.Many;

RWStructuredBuffer<uint> result;

[shader("compute")]
[numthreads(columns, rows, 2)]
void compute_main(uint3 id: SV_DispatchThreadID, uint index: SV_GroupIndex)
{
    result[id.x] = index * columns;
}
