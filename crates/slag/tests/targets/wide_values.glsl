#version 450
#extension GL_EXT_shader_explicit_arithmetic_types_int64 : require

layout(location = 0)
in dvec3 turn_0_0;

layout(location = 2)
in dvec3 turn_1_0;

layout(location = 4)
in dvec3 turn_2_0;

layout(location = 6)
in u64vec2 pair_0;

layout(location = 7)
in u64vec3 many_0;

layout(location = 9)
in vec4 at_0;

flat layout(location = 0)
out u64vec4 entryPointParam_vertices_many_0;

flat layout(location = 2)
out dvec3 entryPointParam_vertices_lines_0[2];

layout(location = 6)
out vec2 entryPointParam_vertices_after_0;

void main()
{
    u64vec4 p_0 = u64vec4(many_0, pair_0.x);
    vec2 p_1 = at_0.xy;
    dvec3 _S1[2] = dvec3[2](turn_0_0, turn_1_0);
    gl_Position = vec4(vec3(dvec3(at_0.xyz) * dmat3x3(turn_0_0, turn_1_0, turn_2_0)), at_0.w);
    entryPointParam_vertices_many_0 = p_0;
    entryPointParam_vertices_lines_0 = _S1;
    entryPointParam_vertices_after_0 = p_1;
}

#version 450
#extension GL_EXT_shader_explicit_arithmetic_types_int64 : require

flat layout(location = 0)
in u64vec4 p_many_0;

flat layout(location = 2)
in dvec3 p_lines_0[2];

layout(location = 6)
in vec2 p_after_0;

layout(location = 0)
out vec4 entryPointParam_pixels_0;

void main()
{
    entryPointParam_pixels_0 = vec4(p_after_0, float(p_many_0.w + p_many_0.x), float(p_lines_0[1].z));
}
