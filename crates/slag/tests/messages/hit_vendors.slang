// What only one vendor has does not go together with what the extension for all devices has.

RaytracingAccelerationStructure scene;
RWStructuredBuffer<uint> results;

[shader("raygeneration")]
void mixed()
{
    float3 attributes = 1;
    RayDesc ray = { float3(0), 0, float3(1), 1 };
    HitObject hit = HitObject::MakeHit(9, scene, 1, 2, 3, 4, ray, attributes);
    hit.SetShaderTableIndex(8);
    results[0] = hit.GetRayFlags();
    hit = HitObject::MakeMiss(RAY_FLAG_FORCE_OPAQUE, 0, ray);
    HitObject::Invoke(hit, attributes);
}
