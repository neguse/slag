// targets: hlsl-6.0 dxil-6.0
// Matrices in both orders that go from one stage to the next.
struct Part
{
    float2x3 pair[2];
    column_major float2x3 turned;
    float n;
};
struct Vertex
{
    float4 at : SV_Position;
    float2x3 one : ONE;
    row_major float2x3 rows[2] : ROWS;
    column_major float2x3 columns[2] : COLUMNS;
    Part part : PART;
};
struct Patch
{
    float edges[3] : SV_TessFactor;
    float inside : SV_InsideTessFactor;
    float2x3 turns[2] : TURNS;
};

uniform int2 k;

void change(inout Vertex v)
{
    v.one[k.x][1] = 3;
    v.rows[k.y][0] = float3(1, 2, 3);
    v.columns[k.y][k.x].z += 1;
    v.part.pair[1][k.x][2] *= 2;
    v.part.turned = v.columns[k.x];
}

float sum(Vertex v)
{
    float some = v.one[0][1] + 10 * v.rows[k.x][k.y][2] + 100 * v.columns[k.y][k.x][1];
    return some + 1000 * (v.part.pair[k.y][1][0] + v.part.turned[k.x][2]) + v.part.n;
}

[shader("vertex")]
Vertex vertices(float2x3 a[2] : A, float n : N)
{
    Vertex v = {};
    v.at = float4(n);
    v.one = a[1];
    v.rows = a;
    v.columns = a;
    v.part.pair = a;
    v.part.n = n;
    change(v);
    return v;
}

[shader("geometry")]
[maxvertexcount(4)]
void copies(line Vertex v[2], inout LineStream<Vertex> to)
{
    Vertex own = v[k.y];
    change(own);
    to.Append(own);
    Vertex other = v[0];
    other.rows[k.x] = v[1].columns[k.y];
    other.columns = other.rows;
    to.Append(other);
    to.RestartStrip();
    to.Append(v[k.x]);
}

[shader("fragment")]
float4 colors(Vertex v) : SV_Target
{
    float2x3 list[2] = v.columns;
    list[k.x][0][1] = 7;
    return float4(sum(v), list[k.y][1][k.x], v.part.pair[k.x][k.y][1], v.rows[1][k.x].z);
}

Patch factors(InputPatch<Vertex, 3> p)
{
    Patch r;
    r.edges = { 1, 2, 3 };
    r.inside = 1;
    r.turns = p[k.x].columns;
    r.turns[k.y][1][0] = 5;
    return r;
}

[shader("hull")]
[domain("tri")]
[partitioning("integer")]
[outputtopology("triangle_cw")]
[outputcontrolpoints(3)]
[patchconstantfunc("factors")]
Vertex points(InputPatch<Vertex, 3> p, uint i : SV_OutputControlPointID)
{
    Vertex v = p[i];
    change(v);
    return v;
}

[shader("domain")]
[domain("tri")]
Vertex surface(Patch c, float3 at : SV_DomainLocation, const OutputPatch<Vertex, 3> p)
{
    Vertex v = p[k.x];
    v.rows = c.turns;
    v.columns[k.y] = p[1].rows[k.x];
    change(v);
    return v;
}
