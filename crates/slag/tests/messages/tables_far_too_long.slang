// targets: dxil
// Such a table is refused before anybody lists its places, which would fill the memory.
struct Row { int numbers[60000]; int count; }
static const Row rows[60000] = { { {}, 8 }, { {}, 9 } };
RWStructuredBuffer<int> o;

[shader("compute")]
[numthreads(1, 1, 1)]
void find(uint3 id : SV_DispatchThreadID)
{
    o[0] = rows[id.x].numbers[id.y] + rows[id.z].count;
}
