// targets: metal-3.2 spirv wgsl dxil
// Apple's compiler only reads plain lists of small numbers rightly, and a list has to name every number.

struct Row { half v[600000]; }
struct Table { Row rows[2]; half last; }
static const Table table = { {}, 1 };
RWStructuredBuffer<float> o;

[shader("compute")]
[numthreads(1, 1, 1)]
void find(uint3 id : SV_DispatchThreadID)
{
    o[0] = table.rows[id.x].v[id.y] + table.last;
}
