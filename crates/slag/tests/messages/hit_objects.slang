// A hit object is not a number that a program can keep anywhere.

RaytracingAccelerationStructure scene;
RWStructuredBuffer<uint> results;

[shader("raygeneration")]
void copied()
{
    RayDesc ray = { float3(0), 0, float3(1), 1 };
    HitObject first = HitObject::MakeMiss(0, ray);
    HitObject second = first;
    first = HitObject::MakeNop();
    results[0] = first.IsNop() + second.IsMiss();
}

[shader("raygeneration")]
void chosen()
{
    RayDesc ray = { float3(0), 0, float3(1), 1 };
    HitObject first = HitObject::MakeMiss(0, ray);
    HitObject second = HitObject::MakeNop();
    HitObject one = results[0] > 1 ? first : second;
    results[0] = one.IsNop();
}
