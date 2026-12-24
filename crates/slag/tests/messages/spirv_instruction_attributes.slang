// The attribute that makes a function one instruction of SPIR-V, and what DXC has instead.

[[vk::spirv_instruction]]
float no_number(float a);

[[vk::spirv_instruction(12, "GLSL.std.450", 1)]]
float too_much(float a);

[[vk::spirv_instruction("GLSL.std.450", 12)]]
float swapped(float a);

static const int SIN = 13;

[[vk::spirv_instruction(SIN, "GLSL.std.450")]]
float by_name(float a);

[[vk::spirv_instruction(12, GLSL)]]
float without_quotes(float a);

[[vk::spirv_instruction(12)]]
static int number;

[[vk::spirv_instruction(12)]]
struct Thing
{
    int value;
}

[[vk::ext_instruction(12, "GLSL.std.450")]]
[[vk::ext_capability(5055)]]
[[vk::ext_extension("SPV_KHR_shader_ballot")]]
float of_dxc([[vk::ext_reference]] inout float a, [[vk::ext_literal]] int b)
{
    return a;
}

[[vk::ext_builtin_input(5055)]]
static uint q;

[[vk::ext_decorate(14)]]
[[vk::ext_execution_mode(31)]]
[[vk::ext_storage_class(5)]]
void main()
{
}
