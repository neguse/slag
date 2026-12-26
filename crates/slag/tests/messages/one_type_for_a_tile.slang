// targets: metal
// Metal lets a shader read what a render target holds, but only as the type in which it is written.

struct Painted
{
    float4 color : SV_Target0;
    uint2 count : SV_Target1;
};

[shader("fragment")]
Painted paint(float3 before : SV_Target0, uint2 count : SV_Target1)
{
    return { float4(before, 1), count + 1 };
}
