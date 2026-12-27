static int counter_0 = 3L;

static float table_0[4L] = { 1.0f, 2.0f, 3.0f, 4.0f };

static int2 pair_0;

struct Ray_0
{
    float3 color_0;
    int depth_0;
    float2x3 turn_0;
};

static Ray_0 sent_0 = { float3(1.0f, 2.0f, 3.0f), 4L, float2x3(float3(1.0f, 2.0f, 3.0f), float3(4.0f, 5.0f, 6.0f)) };

groupshared uint together_0[4L];

struct SLANG_ParameterGroup_Start_0
{
    int2 start_0;
};

cbuffer Start_0 : register(b0)
{
    SLANG_ParameterGroup_Start_0 Start_0;
}

RWStructuredBuffer<uint> seen_0 : register(u0);

RaytracingAccelerationStructure scene_0 : register(t0);

struct Ray_1
{
    float3 color_1;
    int depth_1;
    row_major float2x3 turn_1;
};

export
int next()
{
    counter_0 = int(uint(counter_0) + 2U);
    return counter_0;
}

export
int again()
{
    int _S1 = next();
    return int(uint(_S1) + uint(Start_0.start_0.x));
}

export
float slot(int i_0, float v_0)
{
    float old_0 = table_0[i_0];
    table_0[i_0] = v_0;
    return old_0 + table_0[int(uint(i_0) + 1U)];
}

export
int2 swap(int a_0)
{
    int2 old_1 = pair_0;
    pair_0 = int2(a_0, counter_0);
    return old_1;
}

export
int2 kept()
{
    return pair_0;
}

export
float3 trace(float3 to_0)
{
    sent_0.depth_0 = int(uint(sent_0.depth_0) + 1U);
    Ray_0 Payload_0 = sent_0;
    Ray_1 _S2;
    _S2.color_1 = Payload_0.color_0;
    _S2.depth_1 = Payload_0.depth_0;
    _S2.turn_1 = Payload_0.turn_0;
    RayDesc _S3 = { (float3)0.0f, 0.0f, to_0, 100.0f };
    TraceRay(scene_0, 0U, 255U, 0U, 1U, 0U, _S3, _S2);
    Payload_0.color_0 = _S2.color_1;
    Payload_0.depth_0 = _S2.depth_1;
    Payload_0.turn_0 = _S2.turn_1;
    sent_0 = Payload_0;
    return sent_0.color_0 * sent_0.turn_0[1L].x;
}

export
int depth()
{
    return sent_0.depth_0;
}

export
void share(int i_1)
{
    InterlockedAdd(together_0[i_1], 1U);
    GroupMemoryBarrierWithGroupSync();
    seen_0[i_1] = together_0[i_1] - together_0[int(uint(i_1) + 1U)];
}
