// targets: spirv glsl hlsl metal dxil
// What the threads of a group fill together goes to meshes when all of them have arrived.

struct Visible
{
    uint count;
    uint ids[32];
    bool full;
};

struct Corner
{
    float4 place : SV_Position;
};

groupshared Visible visible;
groupshared float2x3 turns[2];

void add(uint id)
{
    uint at;
    InterlockedAdd(visible.count, 1, at);
    visible.ids[at] = id;
}

// Each thread writes one element, and nothing in the source waits for the others.
[shader("amplification")]
[numthreads(32, 1, 1)]
void sends(uint id : SV_DispatchThreadID)
{
    if ((id & 1) != 0)
        add(id);
    visible.full = false;
    DispatchMesh(1, 1, 1, visible);
}

// It uses the same variable for itself.
[shader("compute")]
[numthreads(32, 1, 1)]
void counts(uint id : SV_DispatchThreadID)
{
    add(id);
}

// Some targets want a struct around it.
[shader("amplification")]
[numthreads(2, 1, 1)]
void turning(uint i : SV_GroupIndex)
{
    turns[i] = float2x3(1, 2, 3, 4, 5, 6) * i;
    DispatchMesh(1, 1, 1, turns);
}

[shader("mesh")]
[numthreads(1, 1, 1)]
[outputtopology("triangle")]
void takes(in payload float2x3 from[2], out vertices Corner corners[3], out indices uint3 numbers[1])
{
    SetMeshOutputCounts(3, 1);
    for (uint k = 0; k < 3; k++)
        corners[k] = { float4(from[1][0][k], from[0][1]) };
    numbers[0] = uint3(0, 1, 2);
}
