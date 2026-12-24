struct Grid
{
    int cells[4];
    float4 color;

    __subscript(int x, int y) -> int { [mutating] ref { return cells[y * 2 + x]; } }
    property int first { [mutating] ref { return cells[0]; } }
    property float green { get { return color.y; } [mutating] ref { return color.y; } }
    int sum() { return cells[0] + cells[1] * 10 + cells[2] * 100 + cells[3] * 1000; }
}
struct Pair
{
    Grid grids[2];
    // One accessor hands on what another gives.
    __subscript(int i) -> int { [mutating] ref { return grids[i & 1][i >> 1, 0]; } }
    // Which part it is depends on a branch.
    property int chosen { [mutating] ref { if (grids[0].cells[3] > 0) return grids[0].first; return grids[1].first; } }
}
static Grid own = {};

void add(inout int n) { n += 10; }

void main()
{
    Grid g = {};
    g[1, 0] = 5;
    add(g.first);
    g[0, 1] = g[1, 0] + 2;
    g.green = 3;
    g.green *= 2;
    own[0, 1] = g.first;
    own[1, 1] += 1;
    add(own[1, 1]);
    printf("%d %f %d\n", g.sum(), g.color.y, own.sum());
    Pair p = {};
    p[0] = 1; p[1] = 2; p[2] = 3; p[3] = 4;
    p.chosen = 7;
    p.grids[0].cells[3] = 1;
    p.chosen += 20;
    printf("%d %d\n", p.grids[0].sum(), p.grids[1].sum());
}
