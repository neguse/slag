// targets: spirv hlsl dxil
// Functions that are one instruction of SPIR-V, but do not fit to it.

[[vk::spirv_instruction(12, "GLSL.std.450")]]
float only_there(float a);

[[vk::spirv_instruction(99999)]]
float no_such_instruction(float a);

[[vk::spirv_instruction(12, "GLSL.std.451")]]
float no_such_set(float a);

[[vk::spirv_instruction(999, "GLSL.std.450")]]
float not_in_the_set(float a);

[[vk::spirv_instruction(129)]]
void without_result(float a, float b);

[[vk::spirv_instruction(224)]]
int with_result(uint a, uint b, uint c);

[[vk::spirv_instruction(12, "GLSL.std.450")]]
float too_many(float a, float b);

[[vk::spirv_instruction(129)]]
float too_few(float a);

struct Angle
{
    float value;

    [[vk::spirv_instruction(12, "GLSL.std.450")]]
    float degrees();

    [[vk::spirv_instruction(12, "GLSL.std.450")]]
    float of(float a);
}

[[vk::spirv_instruction(17)]]
void of_the_module(constexpr int a);

[[vk::spirv_instruction(20)]]
void nothing_to_give();

[[vk::spirv_instruction(253)]]
void jump();

[[vk::spirv_instruction(62)]]
void announced(out float to, float value, constexpr uint access, constexpr uint align);

// No target has this one.
__specialized_for_target(hlsl)
[[vk::spirv_instruction(12, "GLSL.std.450")]]
float nowhere(float a);

RWStructuredBuffer<float> results;

[numthreads(1, 1, 1)]
[shader("compute")]
void fill(uint3 id : SV_DispatchThreadID)
{
    float x = id.x;
    results[0] = only_there(x);
    results[1] = no_such_instruction(x);
    results[2] = no_such_set(x);
    results[3] = not_in_the_set(x);
    without_result(x, x);
    results[4] = with_result(2, 2, 264);
    results[5] = too_many(x, x);
    results[6] = too_few(x);
    Angle angle = { x };
    results[7] = angle.of(x);
    of_the_module(1);
    nothing_to_give();
    jump();
    float y;
    announced(y, x, 2, 4);
    results[8] = nowhere(x);
}
