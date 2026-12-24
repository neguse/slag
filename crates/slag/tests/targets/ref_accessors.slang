// Accessors that give a place. The caller reads and writes a part of its own variable through it.

struct Grid
{
    int cells[4];
    float4 color;

    __subscript(int x, int y) -> int { [mutating] ref { return cells[y * 2 + x]; } }
    property int first { [mutating] ref { return cells[0]; } }
    property float green { get { return color.y; } [mutating] ref { return color.y; } }
}

RWStructuredBuffer<Grid> grids;
groupshared Grid shared;
static Grid own;

void add(inout int n) { n += 10; }

[shader("compute")]
[numthreads(4, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    Grid g = grids[id.x];
    g[1, 0] = 5;
    add(g.first);
    g.green *= 2;
    own = g;
    own[0, 1] += g.first;
    shared[id.x & 1, 1] = own[id.y, 1];
    grids[id.x + 1].first += shared[1, 1];
    grids[id.x] = own;
}
