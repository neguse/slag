// targets: spirv glsl
// What rays and shaders give back stays in variables of its own, and a parameter with 'inout' is a copy.
layout(location = 0) rayPayloadEXT static float4 color;
layout(location = 1) callableDataEXT static float light;

[[vk::spirv_instruction(4446)]]
void ask(uint shader, inout float light);

[[vk::spirv_instruction(4446)]]
void ask_there(uint shader, __ref float light);

[shader("raygeneration")]
void start()
{
    ask(0, light);
    ask_there(0, light);
    ask_there(0, color.x);
}
