// targets: hlsl-6.5 dxil-6.5
// Matrices in both orders that go to mesh shaders and out of them.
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
    Part part : PART;
};
struct Primitive
{
    column_major float2x3 columns[2] : COLUMNS;
};
struct Payload
{
    float4 place;
    float2x3 one;
    row_major float2x3 rows[2];
    column_major float2x3 columns[2];
    Part part;
};

uniform int2 k;
groupshared Payload shared_;

Payload filled()
{
    Payload p = {};
    p.one = float2x3(21, 22, 23, 24, 25, 26);
    p.one[k.x][1] = 3;
    p.rows[k.x] = float2x3(1, 2, 3, 4, 5, 6);
    p.columns = p.rows;
    p.columns[k.y][1][k.x] = 40;
    p.part.pair = p.columns;
    p.part.turned = p.one;
    p.part.n = 9;
    return p;
}

[shader("amplification")]
[numthreads(1, 1, 1)]
void sendsOwn()
{
    Payload p = filled();
    DispatchMesh(1, 2, 1, p);
}

[shader("amplification")]
[numthreads(1, 1, 1)]
void sendsShared()
{
    shared_ = filled();
    shared_.one[k.x][1] += 3;
    shared_.rows[k.x][k.y] = float3(7, 8, 9);
    shared_.part.pair[k.y][1][k.x] = 4;
    DispatchMesh(1, 1, 3, shared_);
}

[shader("mesh")]
[numthreads(1, 1, 1)]
[outputtopology("triangle")]
void draws(in payload Payload p, out vertices Vertex v[3], out primitives Primitive q[2], out indices uint3 t[2])
{
    SetMeshOutputCounts(3, 2);
    t[0] = uint3(0, 1, 2);
    t[1] = uint3(2, 1, 0);
    for (uint i = 0; i < 2; i++)
    {
        Vertex own = {};
        own.at = p.place;
        own.one = p.one;
        own.rows = p.columns;
        own.part = p.part;
        own.part.pair[k.x][k.y][1] = p.rows[k.y][k.x][2] + i;
        v[i] = own;
    }
    v[2].at = float4(1);
    v[2].one = p.part.turned;
    v[2].rows = p.rows;
    v[2].part.pair[0] = p.columns[k.x];
    v[2].part.pair[1] = p.one;
    v[2].part.turned = p.part.pair[k.y];
    v[2].part.n = p.columns[k.x][k.y][2];
    q[0].columns = p.part.pair;
    Primitive last = { p.rows };
    q[1] = last;
}
