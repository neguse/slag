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
