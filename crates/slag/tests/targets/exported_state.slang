// targets: hlsl-6.6 dxil-6.6
// The variables of a library last from one call to the next.

cbuffer Start : register(b0) { int2 start; }
RWStructuredBuffer<uint> seen : register(u0);

static int counter = 3;
static float table[4] = { 1, 2, 3, 4 };
static int2 pair;
groupshared uint together[4];

export int next() { counter += 2; return counter; }
export int again() { return next() + start.x; }

export float slot(int i, float v)
{
    float old = table[i];
    table[i] = v;
    return old + table[i + 1];
}

export int2 swap(int a)
{
    int2 old = pair;
    pair = int2(a, counter);
    return old;
}
export int2 kept() { return pair; }

struct Ray { float3 color; int depth; float2x3 turn; };
RaytracingAccelerationStructure scene : register(t0);
static Ray sent = { float3(1, 2, 3), 4, float2x3(1, 2, 3, 4, 5, 6) };

// The other shaders work on a copy, and the variable has their answer afterwards.
export float3 trace(float3 to)
{
    RayDesc ray = { 0, 0, to, 100 };
    sent.depth += 1;
    TraceRay(scene, 0, 0xff, 0, 1, 0, ray, sent);
    return sent.color * sent.turn[1][0];
}
export int depth() { return sent.depth; }

export void share(int i)
{
    InterlockedAdd(together[i], 1);
    GroupMemoryBarrierWithGroupSync();
    seen[i] = together[i] - together[i + 1];
}
