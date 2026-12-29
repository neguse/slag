// targets: hlsl-5.1
// Before shader model 6.0 HLSL has another compiler. It keeps variables in registers, and only an array that is a whole variable lets a number choose between them.

struct Light
{
    float3 color;
    float2x2 turn;
    float steps[4];
    int count;
};

static Light light = { { 1, 2, 3 }, { 1, 0, 0, 1 }, { 1, 2, 3, 4 }, 4 };
groupshared float4 found[2];
StructuredBuffer<float[3]> triples;
RWStructuredBuffer<float4> result;

// Nobody knows these numbers before the shader runs.
[shader("compute")]
[numthreads(4, 1, 1)]
void places(uint3 id : SV_DispatchThreadID, uint thread : SV_GroupIndex)
{
    light.color[id.x % 3] = 2;
    light.turn[id.y & 1] = float2(3, 4);
    light.turn[id.y & 1][id.z & 1] += 1;
    light.steps[id.z & 3] = triples[id.x][id.y % 3];
    for (uint i = 0; i < id.y; i++)
        light.steps[i & 3] += 1;
    float3 colors = select(light.color > 2, light.color, 1);
    // Other threads write to the other components.
    found[id.y & 1][thread] = colors.x + light.turn[1][0] + light.steps[id.x & 3];
    GroupMemoryBarrierWithGroupSync();
    result[id.x][thread] = found[id.y & 1][thread];
}

// The compiler writes out these rounds by itself.
[shader("compute")]
[numthreads(1, 1, 1)]
void rounds(uint3 id : SV_DispatchThreadID)
{
    for (int i = 0; i < 4; i++)
        light.steps[i] = id[i % 3];
    result[id.x] = light.steps[id.y & 3];
}

struct Stack
{
    uint all[4];
    int top;
};

// Some ways leave a part of the parameter without a value.
bool search(uint wanted, uint most, out Stack way)
{
    way.top = 0;
    for (uint i = 0; i < most; i++)
    {
        switch (uint(result[i].x))
        {
        case 0:
            continue;
        case 1:
            way.all[0] = i;
            break;
        default:
            way.top++;
            break;
        }
        if (result[i].y == wanted)
            return true;
    }
    return false;
}

uint pop(inout Stack s)
{
    s.top--;
    return s.all[s.top];
}

uint sum(__ref uint a, __ref uint b)
{
    a += 10;
    return b;
}

// The compiler loses what is in a `switch` that has only a default.
uint always(uint n)
{
    uint found = 7;
    switch (n)
    {
    case 0:
    default:
        if (n != 3)
            found = n;
        break;
    }
    return found;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void ways(uint3 id : SV_DispatchThreadID)
{
    Stack way, few;
    few.top = 1;
    bool is_found = search(id.x, id.y, way);
    bool3 same = id == way.all[0] && !(id > 2);
    // The function has to see the new value through the other parameter.
    uint n = id.z;
    uint both = sum(n, n);
    result[id.x] = float4(any(same || is_found), way.top, pop(few), both + always(id.y));
}

interface ICounter
{
    [mutating] void add(int n);
    float corner(int i);
};

struct Few : ICounter
{
    int n;
    float all[2];
    [mutating] void add(int k) { n += k; }
    float corner(int i) { return all[i] + n; }
};

struct Many : ICounter
{
    int n;
    float all[4];
    [mutating] void add(int k) { n -= k; }
    float corner(int i) { return all[i] - n; }
};

ICounter counter(uint i)
{
    if (i == 0)
        return Few(1, { 1, 2 });
    return Many(2, { 3, 4, 5, 6 });
}

// The type is known only here, and one of the two has no fourth corner.
[shader("compute")]
[numthreads(1, 1, 1)]
void types(uint3 id : SV_DispatchThreadID)
{
    ICounter c = counter(id.x);
    c.add(3);
    c.add(4);
    result[id.x] = c.corner(1) + (id.x > 0 ? c.corner(3) : 0);
}

struct Vertex
{
    float4 place : SV_Position;
    float planes[2] : SV_ClipDistance;
    float2 corners[3] : CORNER;
    float2x3 turn : TURN;
};

[shader("vertex")]
Vertex vertices(uint i : SV_VertexID, uint k : KEY)
{
    Vertex v = {};
    v.place[k & 3] = 1;
    v.corners[i % 3].y = 2;
    return v;
}

[shader("fragment")]
float4 colors(Vertex v) : SV_Target
{
    // The compiler gives up without a message when this is a whole matrix.
    return float4(EvaluateAttributeAtCentroid(v.turn)[1], v.corners[v.corners[0].x > 0].y);
}

struct Factors
{
    float edges[3] : SV_TessFactor;
    float inside : SV_InsideTessFactor;
};

// Both functions have to name the same structs, also for single values.
Factors divide(InputPatch<float4, 3> all : FROM, OutputPatch<float3, 3> made : MADE)
{
    return { { all[0].w, all[1].w, made[2].x }, 1 };
}

[shader("hull")]
[domain("tri")]
[partitioning("integer")]
[outputtopology("triangle_cw")]
[outputcontrolpoints(3)]
[patchconstantfunc("divide")]
float3 points(InputPatch<float4, 3> from : FROM, uint i : SV_OutputControlPointID) : MADE
{
    return from[i].xyz;
}
