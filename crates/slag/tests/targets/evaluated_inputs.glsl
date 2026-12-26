#version 450

layout(location = 0)
in vec4 v_colors_0[2];

flat layout(location = 2)
in vec2 v_flat_0;

flat layout(location = 3)
in uvec2 v_numbers_0;

layout(location = 5)
in vec3 v_turn_1_0;

layout(location = 0)
out vec4 entryPointParam_fragment_0;

void main()
{
    vec4 sum_0 = interpolateAtSample(v_colors_0[1], int(uint(gl_SampleID))) + interpolateAtOffset(v_colors_0[uint(gl_SampleID) & 1U], vec2(0.0625, -0.125));
    vec2 _S1 = sum_0.zw + vec2(v_numbers_0);
    entryPointParam_fragment_0 = vec4(vec4(sum_0.xy + v_flat_0, _S1).xyz + interpolateAtCentroid(v_turn_1_0), _S1.y);
}

#version 450
#extension GL_EXT_shader_explicit_arithmetic_types_float16 : require
#extension GL_EXT_shader_16bit_storage : require

layout(location = 0)
in f16vec4 color_0;

layout(location = 2)
in f16vec2 turn_1_0;

flat layout(location = 3)
in ivec2 step_0;

layout(location = 0)
out vec4 entryPointParam_small_0;

void main()
{
    f16vec4 sum_0 = interpolateAtOffset(color_0, f16vec2(vec2(0.0625, -0.125))) + interpolateAtOffset(color_0, f16vec2(vec2(step_0) * 0.0625));
    f16vec4 sum_1 = sum_0;
    sum_1.xy = sum_0.xy + interpolateAtSample(turn_1_0, 0);
    entryPointParam_small_0 = vec4(sum_1);
}
