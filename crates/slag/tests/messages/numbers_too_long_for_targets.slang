// targets: glsl metal hlsl
// Only Vulkan has render targets with numbers of 64 bits.

struct Painted
{
    int64_t2 sum : SV_Target0;
    uint64_t key : KEY;
    float4 color : SV_Target2;
};

[shader("fragment")]
Painted paint(float4 at : AT)
{
    return { int64_t2(at.xy), uint64_t(at.x), at };
}
