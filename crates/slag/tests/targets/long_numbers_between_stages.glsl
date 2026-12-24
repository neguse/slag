#version 450
#extension GL_ARB_shader_draw_parameters : require
#extension GL_EXT_shader_explicit_arithmetic_types_int64 : require

layout(location = 0)
in uint64_t mark_0;

flat layout(location = 0)
out uint64_t entryPointParam_place_id_0;

flat layout(location = 1)
out i64vec2 entryPointParam_place_place_0;

flat layout(location = 2)
out uint64_t entryPointParam_place_marks_0[2];

void main()
{
    uint id_0 = uint(gl_VertexIndex) - uint(gl_BaseVertexARB);
    uint64_t v_0 = mark_0 + uint64_t(id_0);
    i64vec2 v_1 = i64vec2(int64_t(id_0), -1L);
    uint64_t _S1[2] = uint64_t[2](0UL, mark_0);
    gl_Position = vec4(0.0);
    entryPointParam_place_id_0 = v_0;
    entryPointParam_place_place_0 = v_1;
    entryPointParam_place_marks_0 = _S1;
}

#version 450
#extension GL_EXT_shader_explicit_arithmetic_types_int64 : require

flat layout(location = 0)
in uint64_t v_id_0;

flat layout(location = 1)
in i64vec2 v_place_0;

flat layout(location = 2)
in uint64_t v_marks_0[2];

layout(location = 0)
out vec4 entryPointParam_shade_0;

void main()
{
    entryPointParam_shade_0 = vec4(float(v_id_0), float(v_place_0.x), float(v_place_0.y), float(v_marks_0[0] + v_marks_0[1]));
}
