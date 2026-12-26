// Indexes that only a call makes wrong, and those into something without a known length.
RWStructuredBuffer<float> sums;
groupshared uint counts[1];

[ForceInline]
float pick(float few[3], int i)
{
    return few[i];
}

[ForceInline]
void count(int i)
{
    InterlockedAdd(counts[i], 1);
}

// This one is called, so nobody knows its index.
float kept(float few[3], int i)
{
    return few[i];
}

[shader("compute")]
[numthreads(1, 1, 1)]
void run(uint3 id : SV_DispatchThreadID)
{
    float few[3] = { 1.0, 2.0, id.x };
    count(1);
    sums[0] = pick(few, -1) + pick(few, 2) + kept(few, 5);
    int before = 0;
    sums[before - 1] = 1.0;
}

struct Corner { float4 place : SV_Position; }

[shader("mesh")]
[numthreads(1, 1, 1)]
[outputtopology("triangle")]
void draw(out vertices Corner corners[3], out indices uint3 faces[1])
{
    SetMeshOutputCounts(4, 2);
    for (uint i = 0; i < 3; i++)
        corners[i] = { float4(i) };
    corners[3] = { float4(1.0) };
    faces[0] = uint3(0, 1, 2);
    faces[1] = uint3(1, 2, 3);
}
