// targets: spirv glsl hlsl metal dxil
// Groups of triangles that another shader starts, and lines.

struct Task
{
    uint ids[4];
    float size;
};

struct Corner
{
    float4 place : SV_Position;
    float3 color : COLOR;
};

struct Side
{
    uint id : SV_PrimitiveID;
    bool hidden : SV_CullPrimitive;
    nointerpolation float2 shade : SHADE;
};

float4x4 view;
groupshared Task task;

// The shader ends two calls deep.
void send(uint count)
{
    DispatchMesh(count, 1, 1, task);
}

void finish(float size)
{
    task.size = size;
    send(4);
}

[shader("amplification")]
[numthreads(1, 1, 1)]
void start(uint3 id : SV_DispatchThreadID)
{
    for (uint i = 0; i < 4; i++)
        task.ids[i] = id.x + i;
    finish(1);
}

[shader("mesh")]
[numthreads(4, 1, 1)]
[outputtopology("triangle")]
void triangles(
    in payload Task from,
    uint i : SV_GroupIndex,
    uint3 group : SV_GroupID,
    out vertices Corner corners[12],
    out indices uint3 numbers[4],
    out primitives Side sides[4])
{
    SetMeshOutputCounts(12, 4);
    for (uint k = 0; k < 3; k++)
    {
        Corner c;
        c.place = mul(view, float4(i, k, from.size, 1));
        c.color = from.ids[i];
        corners[i * 3 + k] = c;
    }
    numbers[i] = uint3(0, 1, 2) + i * 3;
    Side s;
    s.id = i;
    s.hidden = from.ids[i] == 0;
    s.shade = group.x;
    sides[i] = s;
}

[shader("mesh")]
[numthreads(1, 1, 1)]
[outputtopology("line")]
void border(out vertices Corner ends[2], out indices uint2 numbers[1])
{
    SetMeshOutputCounts(2, 1);
    ends[0] = { float4(0, 0, 0, 1), float3(1) };
    ends[1] = { float4(1, 0, 0, 1), float3(0) };
    numbers[0] = uint2(0, 1);
}
