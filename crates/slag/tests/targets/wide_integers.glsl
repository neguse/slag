#version 450
#extension GL_EXT_shader_explicit_arithmetic_types_int64 : require

layout(location = 0)
in u64vec2 pair_0;

layout(location = 1)
in u64vec3 many_0;

layout(location = 3)
in vec4 at_0;

flat layout(location = 0)
out i64vec4 entryPointParam_vertices_many_0;

flat layout(location = 2)
out u64vec3 entryPointParam_vertices_lines_0[2];

layout(location = 6)
out vec2 entryPointParam_vertices_after_0;

void main()
{
    i64vec4 p_0 = i64vec4(u64vec4(many_0, pair_0.x));
    vec2 p_1 = at_0.xy;
    u64vec3 _S1[2] = u64vec3[2](many_0, many_0.zxy);
    gl_Position = at_0;
    entryPointParam_vertices_many_0 = p_0;
    entryPointParam_vertices_lines_0 = _S1;
    entryPointParam_vertices_after_0 = p_1;
}

#version 450
#extension GL_EXT_shader_explicit_arithmetic_types_int64 : require

flat layout(location = 0)
in i64vec4 p_many_0;

flat layout(location = 2)
in u64vec3 p_lines_0[2];

layout(location = 6)
in vec2 p_after_0;

layout(location = 0)
out vec4 entryPointParam_pixels_0;

void main()
{
    entryPointParam_pixels_0 = vec4(p_after_0, float(int64_t(uint64_t(p_many_0.w) + uint64_t(p_many_0.x))), float(p_lines_0[1].z));
}
