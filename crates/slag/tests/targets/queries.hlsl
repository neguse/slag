static RayQuery<0U> shared_0;

RaytracingAccelerationStructure scene_0 : register(t0);

struct Scene_0
{
    float reach_0;
};

cbuffer far_0 : register(b0, space1)
{
    Scene_0 far_0;
}

RaytracingAccelerationStructure far_geometry_0 : register(t0, space1);

RWStructuredBuffer<float4> results_0 : register(u0);

struct RayDesc_0
{
    float3 Origin_0;
    float TMin_0;
    float3 Direction_0;
    float TMax_0;
};

RayDesc_0 ray_to_0(float3 place_0, float reach_1)
{
    RayDesc_0 _S1 = { (float3)0.0f, 0.0099999997764825821f, normalize(place_0), reach_1 };
    return _S1;
}

bool is_hidden_0(float3 place_1)
{
    RayQuery<516U> search_0;
    RayDesc_0 ray_0 = ray_to_0(place_1, far_0.reach_0);
    RayDesc _S2 = { ray_0.Origin_0, ray_0.TMin_0, ray_0.Direction_0, ray_0.TMax_0 };
    search_0.TraceRayInline(far_geometry_0, 516U, 15U, _S2);
    uint search_1 = 0U;
    for(;;)
    {
        bool _S3 = search_0.Proceed();
        if(!_S3)
        {
            break;
        }
        search_1 = search_1 + 1U;
    }
    return (search_0.CommittedStatus() != 0U) && (search_1 < 10U);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void nearest(uint3 id_0 : SV_DispatchThreadID)
{
    RayQuery<0U> query_0;
    RayDesc_0 ray_1 = ray_to_0(float3(id_0), 100.0f);
    RayDesc _S4 = { ray_1.Origin_0, ray_1.TMin_0, ray_1.Direction_0, ray_1.TMax_0 };
    query_0.TraceRayInline(scene_0, 16U, 255U, _S4);
    for(;;)
    {
        bool _S5 = query_0.Proceed();
        if(!_S5)
        {
            break;
        }
        if(query_0.CandidateType() == 0U)
        {
            if((query_0.CandidateTriangleRayT() > 1.0f) && (query_0.CandidateTriangleBarycentrics().x < 0.5f))
            {
                query_0.CommitNonOpaqueTriangleHit();
            }
        }
        else
        {
            if(query_0.CandidateObjectRayDirection().y > 0.0f)
            {
                query_0.CommitProceduralPrimitiveHit(length(query_0.CandidateObjectRayOrigin()));
            }
            else
            {
                if(query_0.CandidatePrimitiveIndex() == 7U)
                {
                    query_0.Abort();
                }
            }
        }
    }
    uint _S6 = id_0.x;
    float4 _S7;
    if(query_0.CommittedStatus() == 1U)
    {
        float _S8 = float(query_0.RayFlags());
        float3 _S9 = float4(query_0.CommittedRayT(), query_0.CommittedTriangleBarycentrics(), _S8).xyz + mul(float4(query_0.CommittedObjectRayOrigin(), 1.0f), query_0.CommittedObjectToWorld4x3()) + mul(transpose(query_0.CommittedWorldToObject4x3()), float4(query_0.WorldRayDirection(), query_0.RayTMin()));
        float4 text_0 = float4(_S9, _S8 + float(query_0.CommittedInstanceIndex() + query_0.CommittedInstanceID() * 2U) + float(query_0.CommittedPrimitiveIndex() + query_0.CommittedGeometryIndex() * 2U));
        float4 _S10;
        if(query_0.CommittedTriangleFrontFace())
        {
            _S10 = text_0;
        }
        else
        {
            _S10 = -text_0;
        }
        _S7 = _S10;
    }
    else
    {
        _S7 = (float4)0.0f;
    }
    results_0[_S6] = _S7;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void several(uint3 id_1 : SV_DispatchThreadID)
{
    RayQuery<1U> queries_0[3L];
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < 3L))
        {
            break;
        }
        RayDesc_0 ray_2 = ray_to_0(float3(id_1 + uint(i_0)), 10.0f);
        RayDesc _S11 = { ray_2.Origin_0, ray_2.TMin_0, ray_2.Direction_0, ray_2.TMax_0 };
        queries_0[i_0].TraceRayInline(scene_0, 1U, 255U, _S11);
        queries_0[i_0].Proceed();
        i_0 = i_0 + 1L;
    }
    RayDesc_0 ray_3 = ray_to_0(float3(id_1), 10.0f);
    RayDesc _S12 = { ray_3.Origin_0, ray_3.TMin_0, ray_3.Direction_0, ray_3.TMax_0 };
    shared_0.TraceRayInline(scene_0, 0U, 255U, _S12);
    shared_0.Proceed();
    uint _S13 = id_1.x;
    uint _S14 = id_1.x % 3U;
    float _S15 = float(queries_0[_S14].RayFlags());
    float3 _S16 = float4(queries_0[_S14].CommittedRayT(), queries_0[_S14].CommittedTriangleBarycentrics(), _S15).xyz + mul(float4(queries_0[_S14].CommittedObjectRayOrigin(), 1.0f), queries_0[_S14].CommittedObjectToWorld4x3()) + mul(transpose(queries_0[_S14].CommittedWorldToObject4x3()), float4(queries_0[_S14].WorldRayDirection(), queries_0[_S14].RayTMin()));
    float4 text_1 = float4(_S16, _S15 + float(queries_0[_S14].CommittedInstanceIndex() + queries_0[_S14].CommittedInstanceID() * 2U) + float(queries_0[_S14].CommittedPrimitiveIndex() + queries_0[_S14].CommittedGeometryIndex() * 2U));
    float4 _S17;
    if(queries_0[_S14].CommittedTriangleFrontFace())
    {
        _S17 = text_1;
    }
    else
    {
        _S17 = -text_1;
    }
    float _S18 = float(shared_0.RayFlags());
    float3 _S19 = float4(shared_0.CommittedRayT(), shared_0.CommittedTriangleBarycentrics(), _S18).xyz + mul(float4(shared_0.CommittedObjectRayOrigin(), 1.0f), shared_0.CommittedObjectToWorld4x3()) + mul(transpose(shared_0.CommittedWorldToObject4x3()), float4(shared_0.WorldRayDirection(), shared_0.RayTMin()));
    float4 text_2 = float4(_S19, _S18 + float(shared_0.CommittedInstanceIndex() + shared_0.CommittedInstanceID() * 2U) + float(shared_0.CommittedPrimitiveIndex() + shared_0.CommittedGeometryIndex() * 2U));
    float4 _S20;
    if(shared_0.CommittedTriangleFrontFace())
    {
        _S20 = text_2;
    }
    else
    {
        _S20 = -text_2;
    }
    results_0[_S13] = _S17 + _S20;
}

float4 shade(float3 place_2 : PLACE) : SV_Target
{
    bool _S21 = is_hidden_0(place_2);
    return (float4)(_S21 ? 0.20000000298023224f : 1.0f);
}
