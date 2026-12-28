// targets: glsl hlsl metal wgsl
// GLSL has no short form for them in an expression.
struct Cell { uint count; float3 sum; };

static uint seen[40000] = {};
static Cell cells[32][64] = {};
RWStructuredBuffer<float> result;

struct Table { float data[5000]; };

[noinline] Table empty() { return {}; }

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    seen[id.x] += 1;
    cells[id.x][id.y].count += seen[id.z];
    Table t = empty();
    t.data[id.x] = 1.0;
    result[0] = cells[id.y][id.x].count + cells[id.z][id.x].sum.y + t.data[id.y];
}
