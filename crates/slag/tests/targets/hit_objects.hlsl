RaytracingAccelerationStructure scene_0 : register(t0);

RWTexture2D<float4> image_0 : register(u0);

struct RayDesc_0
{
    float3 Origin_0;
    float TMin_0;
    float3 Direction_0;
    float TMax_0;
};

struct [raypayload] Path_0
{
    float4 color_0 : read(caller, anyhit, closesthit, miss) : write(caller, anyhit, closesthit, miss);
    uint depth_0 : read(caller, anyhit, closesthit, miss) : write(caller, anyhit, closesthit, miss);
};

static const Path_0 _S2 = { (float4)0.0f, 0U };

struct BuiltInTriangleIntersectionAttributes_0
{
    float2 barycentrics_0;
};

struct Ball_0
{
    float3 normal_0;
};

struct [raypayload] Shadow_0
{
    bool isLit_0 : read(caller, anyhit, closesthit, miss) : write(caller, anyhit, closesthit, miss);
};

static const Shadow_0 _S6 = { false };

RayDesc_0 rayTo_0(float3 to_0)
{
    RayDesc_0 _S1 = { (float3)0.0f, 0.0099999997764825821f, to_0, 100.0f };
    return _S1;
}

[shader("raygeneration")]
void start()
{
    uint2 at_0 = DispatchRaysIndex().xy;
    Path_0 path_0 = _S2;
    RayDesc_0 Ray_0 = rayTo_0(float3(float2(at_0), 1.0f));
    dx::HitObject hit_0;
    RayDesc _S3 = { Ray_0.Origin_0, Ray_0.TMin_0, Ray_0.Direction_0, Ray_0.TMax_0 };
    hit_0 = dx::HitObject::TraceRay(scene_0, 0U, 255U, 0U, 1U, 0U, _S3, path_0);
    uint CoherenceHint_0;
    if(hit_0.IsHit())
    {
        CoherenceHint_0 = hit_0.GetInstanceID() * 4U + hit_0.GetGeometryIndex();
    }
    else
    {
        CoherenceHint_0 = 0U;
    }
    dx::MaybeReorderThread(hit_0, CoherenceHint_0, 8U);
    dx::HitObject::Invoke(hit_0, path_0);
    if(hit_0.IsHit() && (hit_0.GetHitKind() == 254U))
    {
        float2 _S4 = path_0.color_0.xy;
        BuiltInTriangleIntersectionAttributes_0 attributes_0;
        hit_0.GetAttributes(attributes_0);
        path_0.color_0.xy = _S4 + attributes_0.barycentrics_0;
        path_0.color_0.xyz = path_0.color_0.xyz + mul(float4(hit_0.GetObjectRayOrigin(), 1.0f), float4x3((float3)1.0f, (float3)1.0f, (float3)1.0f, (float3)1.0f));
    }
    else
    {
        if(hit_0.IsHit())
        {
            Ball_0 attributes_1;
            hit_0.GetAttributes(attributes_1);
            path_0.color_0.xyz = attributes_1.normal_0;
        }
    }
    image_0[at_0] = path_0.color_0;
}

[shader("raygeneration")]
void choose()
{
    uint3 _S5 = DispatchRaysIndex();
    uint2 at_1 = _S5.xy;
    Shadow_0 shadow_0 = _S6;
    dx::HitObject hits_0[2L];
    hits_0[int(0)] = dx::HitObject::MakeNop();
    RayDesc_0 Ray_1 = rayTo_0(float3(float2(at_1), 2.0f));
    RayDesc _S7 = { Ray_1.Origin_0, Ray_1.TMin_0, Ray_1.Direction_0, Ray_1.TMax_0 };
    hits_0[1L] = dx::HitObject::MakeMiss(1U, 2U, _S7);
    hits_0[int(0)].SetShaderTableIndex(_S5.x);
    dx::MaybeReorderThread(_S5.x, 4U);
    uint _S8 = _S5.x & 1U;
    if(hits_0[_S8].IsNop())
    {
        dx::MaybeReorderThread(hits_0[_S8]);
    }
    dx::HitObject::Invoke(hits_0[1L], shadow_0);
    float _S9;
    if(shadow_0.isLit_0)
    {
        _S9 = hits_0[1L].GetRayTMin();
    }
    else
    {
        _S9 = float(hits_0[int(0)].GetShaderTableIndex());
    }
    image_0[at_1] = (float4)_S9;
}

[shader("closesthit")]
void bounce(inout Path_0 path_1, BuiltInTriangleIntersectionAttributes_0 at_2)
{
    uint _S10 = path_1.depth_0;
    path_1.depth_0 = _S10 + 1U;
    if(_S10 > 3U)
    {
        return;
    }
    RayDesc_0 Ray_2 = rayTo_0(WorldRayDirection());
    dx::HitObject hit_1;
    RayDesc _S11 = { Ray_2.Origin_0, Ray_2.TMin_0, Ray_2.Direction_0, Ray_2.TMax_0 };
    hit_1 = dx::HitObject::TraceRay(scene_0, 0U, 255U, 0U, 1U, 0U, _S11, path_1);
    if(!hit_1.IsMiss())
    {
        dx::HitObject::Invoke(hit_1, path_1);
    }
}
