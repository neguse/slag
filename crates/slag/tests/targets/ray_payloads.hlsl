RaytracingAccelerationStructure scene_0 : register(t0);

RWStructuredBuffer<float4> results_0 : register(u0);

struct [raypayload] RayPayload_t_0
{
    float4 data_0 : read(caller, anyhit, closesthit, miss) : write(caller, anyhit, closesthit, miss);
};

struct [raypayload] RayPayload_t_1
{
    float data_1[3L] : read(caller, anyhit, closesthit, miss) : write(caller, anyhit, closesthit, miss);
};

struct [raypayload] DummyRayPayload_0
{
    uint _slang_dummy_0 : read(caller, anyhit, closesthit, miss) : write(caller, anyhit, closesthit, miss);
};

struct [raypayload] Part_0
{
    bool hit_0 : read(caller, anyhit, closesthit, miss) : write(caller, anyhit, closesthit, miss);
    float2x3 turn_0 : read(caller, anyhit, closesthit, miss) : write(caller, anyhit, closesthit, miss);
};

struct [raypayload] Part_1
{
    bool hit_1 : read(caller, anyhit, closesthit, miss) : write(caller, anyhit, closesthit, miss);
    row_major float2x3 turn_1 : read(caller, anyhit, closesthit, miss) : write(caller, anyhit, closesthit, miss);
};

struct [raypayload] Said_0
{
    float seen_0 : read(caller) : write(closesthit, miss);
    float left_0 : read(anyhit) : write(caller, anyhit);
};

static const float _S10[3L] = { 1.0f, 2.0f, 3.0f };

static const Part_0 _S11 = { false, (float2x3)0.0f };

struct ForceVarIntoStructTemporarily_t_0
{
    float data_2;
};

struct DummyCallablePayload_0
{
    uint _slang_dummy_1;
};

struct HitAttributes_t_0
{
    float2 data_3;
};

struct [raypayload] RayPayload_t_2
{
    Said_0 said_1;
    uint count_0 : read(caller, anyhit, closesthit, miss) : write(caller, anyhit, closesthit, miss);
};

struct HitAttributes_t_1
{
    float data_4[2L];
};

struct DummyHitAttributes_0
{
    uint _slang_dummy_2;
};

static const DummyHitAttributes_0 _S18 = { 0U };

void trace_0(inout float4 payload_0, uint miss_0)
{
    RayPayload_t_0 _S1;
    _S1.data_0 = payload_0;
    RayDesc _S2 = { (float3)0.0f, 0.0f, (float3)1.0f, 1.0f };
    TraceRay(scene_0, 0U, 255U, 0U, 1U, miss_0, _S2, _S1);
    payload_0 = _S1.data_0;
}

void trace_1(inout float payload_1[3L], uint miss_1)
{
    RayPayload_t_1 _S3;
    _S3.data_1 = payload_1;
    RayDesc _S4 = { (float3)0.0f, 0.0f, (float3)1.0f, 1.0f };
    TraceRay(scene_0, 0U, 255U, 0U, 1U, miss_1, _S4, _S3);
    payload_1 = _S3.data_1;
}

void trace_2(uint miss_2)
{
    DummyRayPayload_0 _S5;
    RayDesc _S6 = { (float3)0.0f, 0.0f, (float3)1.0f, 1.0f };
    TraceRay(scene_0, 0U, 255U, 0U, 1U, miss_2, _S6, _S5);
}

void trace_3(inout Part_0 payload_2, uint miss_3)
{
    Part_1 _S7;
    _S7.hit_1 = payload_2.hit_0;
    _S7.turn_1 = payload_2.turn_0;
    RayDesc _S8 = { (float3)0.0f, 0.0f, (float3)1.0f, 1.0f };
    TraceRay(scene_0, 0U, 255U, 0U, 1U, miss_3, _S8, _S7);
    payload_2.hit_0 = _S7.hit_1;
    payload_2.turn_0 = _S7.turn_1;
}

void trace_4(inout Said_0 payload_3, uint miss_4)
{
    RayDesc _S9 = { (float3)0.0f, 0.0f, (float3)1.0f, 1.0f };
    TraceRay(scene_0, 0U, 255U, 0U, 1U, miss_4, _S9, payload_3);
}

[shader("raygeneration")]
void every()
{
    float4 color_0 = (float4)1.0f;
    trace_0(color_0, 0U);
    float list_0[3L] = _S10;
    trace_1(list_0, 1U);
    trace_2(2U);
    Part_0 _S12 = _S11;
    trace_3(_S12, 3U);
    Part_0 _S13 = _S12;
    Said_0 said_0 = (Said_0)0;
    trace_4(said_0, 4U);
    ForceVarIntoStructTemporarily_t_0 _S14;
    _S14.data_2 = color_0.y;
    CallShader(0U, _S14);
    color_0.y = _S14.data_2;
    DummyCallablePayload_0 _S15;
    CallShader(1U, _S15);
    results_0[int(0)] = color_0 * list_0[2L] + _S13.turn_0[1L].xyzz * said_0.seen_0;
}

[shader("miss")]
void number(inout RayPayload_t_0 color_1)
{
    color_1.data_0.w = 2.0f;
}

[shader("miss")]
void numbers(inout RayPayload_t_1 list_1)
{
    list_1.data_1[1L] = list_1.data_1[1L] + list_1.data_1[int(0)];
}

[shader("miss")]
void none(inout DummyRayPayload_0 nothing_0)
{
    results_0[1L] = (float4)3.0f;
}

[shader("miss")]
void without(inout DummyRayPayload_0 payload_4)
{
    results_0[1L] = (float4)4.0f;
}

[shader("closesthit")]
void part(inout Part_1 p_0, HitAttributes_t_0 attributes_0)
{
    p_0.hit_1 = !p_0.hit_1;
    float3 _S16 = WorldRayOrigin();
    float2x3 _S17 = p_0.turn_1;
    _S17[1L] = _S16;
    p_0.turn_1 = _S17;
}

[shader("closesthit")]
void place(inout DummyRayPayload_0 payload_5, HitAttributes_t_0 at_0)
{
    results_0[1L] = at_0.data_3.xyxy;
}

[shader("anyhit")]
void both(inout RayPayload_t_2 payload_6, HitAttributes_t_1 at_1)
{
    payload_6.count_0 = 3U;
    payload_6.said_1.seen_0 = payload_6.said_1.left_0 * at_1.data_4[1L];
}

[shader("callable")]
void change(inout ForceVarIntoStructTemporarily_t_0 x_0)
{
    x_0.data_2 = x_0.data_2 * 2.0f;
}

[shader("intersection")]
void empty()
{
    ReportHit(1.0f, 0U, _S18);
    ReportHit(2.0f, 0U, _S18);
}
