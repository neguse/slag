// targets: spirv glsl hlsl dxil

struct Path { float4 color; uint depth; };
struct Shadow { bool isLit; };
struct Ball { float3 normal; };

RaytracingAccelerationStructure scene;
RWTexture2D<float4> image;

RayDesc rayTo(float3 to) { return { float3(0), 0.01, to, 100 }; }

// Only looks at the hit, so the variable of the caller is enough.
uint keyOf(HitObject hit) { return hit.IsHit() ? hit.GetInstanceID() * 4 + hit.GetGeometryIndex() : 0; }

HitObject find(float3 to, inout Path path)
{
    return HitObject::TraceRay(scene, RAY_FLAG_NONE, 0xff, 0, 1, 0, rayTo(to), path);
}

[shader("raygeneration")]
void start()
{
    uint2 at = DispatchRaysIndex().xy;
    Path path = { float4(0), 0 };
    HitObject hit = find(float3(at, 1), path);
    ReorderThread(hit, keyOf(hit), 8);
    HitObject::Invoke(hit, path);
    if (hit.IsHit() && hit.GetHitKind() == HIT_KIND_TRIANGLE_FRONT_FACE)
    {
        path.color.xy += hit.GetAttributes<BuiltInTriangleIntersectionAttributes>().barycentrics;
        path.color.xyz += mul(float4(hit.GetObjectRayOrigin(), 1), transpose(float3x4(1)));
    }
    else if (hit.IsHit()) path.color.xyz = hit.GetAttributes<Ball>().normal;
    image[at] = path.color;
}

[shader("raygeneration")]
void choose()
{
    uint2 at = DispatchRaysIndex().xy;
    Shadow shadow = { false };
    HitObject hits[2];
    hits[0] = HitObject::MakeNop();
    hits[1] = HitObject::MakeMiss(RAY_FLAG_FORCE_OPAQUE, 2, rayTo(float3(at, 2)));
    hits[0].SetShaderTableIndex(at.x);
    ReorderThread(at.x, 4);
    if (hits[at.x & 1].IsNop()) ReorderThread(hits[at.x & 1]);
    HitObject::Invoke(hits[1], shadow);
    image[at] = shadow.isLit ? hits[1].GetRayTMin() : hits[0].GetShaderTableIndex();
}

[shader("closesthit")]
void bounce(inout Path path, BuiltInTriangleIntersectionAttributes at)
{
    if (path.depth++ > 3) return;
    HitObject hit = find(WorldRayDirection(), path);
    if (!hit.IsMiss()) HitObject::Invoke(hit, path);
}
