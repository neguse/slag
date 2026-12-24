// targets: spirv glsl hlsl metal
// Functions that are one instruction of SPIR-V. The other targets take the bodies.

RWStructuredBuffer<uint> counts;

[[vk::spirv_instruction(12, "GLSL.std.450")]]
float2 to_degrees(float2 a)
{
    return degrees(a);
}

[[vk::spirv_instruction(81)]]
float part(float2 a, constexpr int at)
{
    return a[at];
}

// An address is what the instruction gets for these.
[[vk::spirv_instruction(35, "GLSL.std.450")]]
float split(float a, out float whole)
{
    whole = trunc(a);
    return a - whole;
}

[[vk::spirv_instruction(234)]]
uint count(__ref uint at, constexpr uint scope, constexpr uint order, uint n)
{
    uint before;
    InterlockedAdd(at, n, before);
    return before;
}

// Only the module can say what these need, so GLSL has to say it too.
[[vk::spirv_instruction(4428)]]
bool in_all(bool a)
{
    return WaveActiveAllTrue(a);
}

[[vk::spirv_instruction(5380)]]
void drop()
{
    discard;
}

// One target takes the instruction, though the others share a body.
__specialized_for_target(glsl)
[[vk::spirv_instruction(8, "GLSL.std.450")]]
float down(float a);

float down(float a)
{
    return floor(a);
}

[shader("fragment")]
float4 pixel(float2 uv : TEXCOORD0) : SV_Target
{
    float whole;
    float rest = split(uv.x, whole);
    if (in_all(rest > 0.5))
        drop();
    uint before = count(counts[1], 1, 0, 2);
    return float4(to_degrees(uv), rest + whole + part(uv, 1), down(uv.y) + before);
}
