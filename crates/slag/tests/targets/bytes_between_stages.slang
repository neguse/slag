// targets: spirv metal glsl
// Vulkan has no variables of 8 bits between stages, and Metal has no render targets of 8 bits.

struct Passed
{
    float4 place : SV_Position;
    int8_t depth : DEPTH;
    uint8_t3 parts[2] : PARTS;
};
struct Painted
{
    int8_t depth : SV_Target0;
    uint8_t3 parts : SV_Target1;
};

[shader("vertex")]
Passed place(int8_t2 at : AT, uint8_t3 parts : PARTS)
{
    return { float4(at.x, at.y, 0, 1), at.x, { parts, parts.zyx } };
}

[shader("fragment")]
Painted paint(Passed p)
{
    return { p.depth, p.parts[1] };
}
