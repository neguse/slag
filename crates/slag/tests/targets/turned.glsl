#version 450
#extension GL_ARB_shader_draw_parameters : require

layout(location = 0)
in vec2 rows_0_0;

layout(location = 1)
in vec2 rows_1_0;

layout(location = 2)
in vec2 rows_2_0;

layout(location = 3)
in vec3 columns_0_0;

layout(location = 4)
in vec3 columns_1_0;

layout(location = 0)
out vec3 entryPointParam_turn_rows_0_0;

layout(location = 1)
out vec3 entryPointParam_turn_rows_1_0;

layout(location = 2)
out vec2 entryPointParam_turn_columns_0_0;

layout(location = 3)
out vec2 entryPointParam_turn_columns_1_0;

layout(location = 4)
out vec2 entryPointParam_turn_columns_2_0;

layout(location = 5)
out vec3 entryPointParam_turn_several_0_0_0;

layout(location = 6)
out vec3 entryPointParam_turn_several_0_1_0;

layout(location = 7)
out vec3 entryPointParam_turn_several_1_0_0;

layout(location = 8)
out vec3 entryPointParam_turn_several_1_1_0;

flat layout(location = 9)
out ivec2 entryPointParam_turn_counts_0_0;

flat layout(location = 10)
out ivec2 entryPointParam_turn_counts_1_0;

flat layout(location = 11)
out ivec2 entryPointParam_turn_counts_2_0;

void main()
{
    mat3x2 rows_0 = mat3x2(rows_0_0, rows_1_0, rows_2_0);
    mat2x3 v_0 = mat2x3(columns_0_0, columns_1_0);
    mat3x2 columns_0 = transpose(v_0);
    mat2x3 v_1 = transpose(rows_0);
    vec3 _S1 = v_1[0U];
    vec3 _S2 = v_1[1U];
    mat3x2 _S3 = transpose(v_0);
    vec2 _S4 = _S3[0U];
    vec2 _S5 = _S3[1U];
    vec2 _S6 = _S3[2U];
    mat2x3 _S7 = transpose(rows_0);
    vec3 _S8 = _S7[0U];
    vec3 _S9 = _S7[1U];
    gl_Position = vec4(rows_0[(uint(gl_VertexIndex) - uint(gl_BaseVertexARB)) % 3U], columns_0[1]);
    entryPointParam_turn_rows_0_0 = _S1;
    entryPointParam_turn_rows_1_0 = _S2;
    entryPointParam_turn_columns_0_0 = _S4;
    entryPointParam_turn_columns_1_0 = _S5;
    entryPointParam_turn_columns_2_0 = _S6;
    entryPointParam_turn_several_0_0_0 = columns_0_0;
    entryPointParam_turn_several_0_1_0 = columns_1_0;
    entryPointParam_turn_several_1_0_0 = _S8;
    entryPointParam_turn_several_1_1_0 = _S9;
    entryPointParam_turn_counts_0_0 = ivec2(1, 2);
    entryPointParam_turn_counts_1_0 = ivec2(3, 4);
    entryPointParam_turn_counts_2_0 = ivec2(5, 6);
}

#version 450

layout(location = 1)
in vec3 v_rows_1_0;

layout(location = 2)
in vec2 v_columns_0_0;

layout(location = 3)
in vec2 v_columns_1_0;

layout(location = 4)
in vec2 v_columns_2_0;

layout(location = 7)
in vec3 v_several_1_0_0;

layout(location = 8)
in vec3 v_several_1_1_0;

flat layout(location = 11)
in ivec2 v_counts_2_0;

layout(location = 0)
out vec4 entryPointParam_show_0;

void main()
{
    mat2x3 _S1 = transpose(mat3x2(v_columns_0_0, v_columns_1_0, v_columns_2_0));
    mat3x2 _S2 = transpose(mat2x3(v_several_1_0_0, v_several_1_1_0));
    entryPointParam_show_0 = vec4(v_rows_1_0 * _S1 + _S2[2], _S1[1].z, float(v_counts_2_0.y));
}
