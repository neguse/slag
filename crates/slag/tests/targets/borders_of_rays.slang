// targets: hlsl-6.6 dxil-6.6
// Matrices in both orders that a ray carries.
struct Part
{
    float2x3 pair[2];
    column_major float2x3 turned;
    float n;
};
struct Payload
{
    float4 place;
    float2x3 one;
    row_major float2x3 rows[2];
    column_major float2x3 columns[2];
    Part part;
};
struct Hit
{
    column_major float2x2 turn;
    float2 at;
};

uniform int2 k;
RaytracingAccelerationStructure scene;
RWStructuredBuffer<float> results;

void change(inout Payload p)
{
    p.one[k.x][1] = 3;
    p.rows[k.y][0] = float3(1, 2, 3);
    p.columns[k.y][k.x].z += 1;
    p.part.pair[1][k.x][2] *= 2;
    p.part.turned = p.columns[k.x];
}

void turn(inout float2x3 m, inout column_major float2x3 list[2])
{
    m[k.x] = list[k.y][k.x].zyx;
    list[k.y][1][k.x] = 70;
}

float sum(Payload v)
{
    float some = v.one[0][1] + 10 * v.rows[k.x][k.y][2] + 100 * v.columns[k.y][k.x][1];
    return some + 1000 * (v.part.pair[k.y][1][0] + v.part.turned[k.x][2]) + v.part.n;
}

[shader("raygeneration")]
void start()
{
    Payload p = {};
    p.rows[k.x] = float2x3(1, 2, 3, 4, 5, 6);
    p.part.pair = p.rows;
    p.part.n = 5;
    change(p);
    RayDesc ray = { float3(0), 0, float3(1), 10 };
    TraceRay(scene, 0, 255, 0, 0, 0, ray, p);
    results[0] = sum(p);
    change(p);
    CallShader(3, p);
    results[1] = sum(p);
    CallShader(4, p.part);
    results[2] = sum(p);
}

[shader("closesthit")]
void hits(inout Payload p, in Hit h)
{
    change(p);
    p.rows[k.x] = float2x3(h.turn[k.y].x) + h.at.y;
    p.part.pair = p.columns;
    RayDesc ray = { float3(0), 0, float3(1), 10 };
    TraceRay(scene, 0, 255, 0, 0, 0, ray, p);
    p.one[k.y][k.x] = sum(p);
}

void end(inout Payload p, int which)
{
    p.one[1][k.y] = 50;
    if (which == 0)
        IgnoreHit();
    p.columns[k.x][0][k.y] = 60;
}

[shader("anyhit")]
void mayEnd(inout Payload p, in Hit h)
{
    turn(p.one, p.columns);
    end(p, k.x);
    p.rows = p.columns;
    if (k.y == 0)
        AcceptHitAndEndSearch();
    p.part.pair = p.rows;
}

[shader("miss")]
void misses(inout Payload p)
{
    Payload own = p;
    change(own);
    results[0] = sum(own);
    p.part = own.part;
    p.columns[k.x] = own.rows[k.y];
}

[shader("callable")]
void answers(inout Part p)
{
    p.pair[k.x] = p.turned;
    p.turned[k.y][k.x] = 30;
}

[shader("intersection")]
void cuts()
{
    Hit h = {};
    h.turn[k.x][k.y] = 3;
    h.turn[1][0] += 4;
    h.at.y = 2;
    ReportHit(3, 1, h);
}
