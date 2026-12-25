#version 450

struct Light_0
{
    vec3 color_0;
    float falloff_0[2];
};

struct Push_0
{
    vec4 view_0[4];
    vec4 rows_0[3];
    vec3 columns_0[4];
    vec2 turn_0[2];
    ivec2 steps_0[2];
    float weights_0[3];
    vec4 planes_0[4];
    Light_0 lights_0[2];
};

layout(push_constant)
layout(std430) uniform block_Push_0
{
    vec4 view_0[4];
    vec4 rows_0[3];
    vec3 columns_0[4];
    vec2 turn_0[2];
    ivec2 steps_0[2];
    float weights_0[3];
    vec4 planes_0[4];
    Light_0 lights_0[2];
} push_0;

layout(std430, binding = 0) buffer StructuredBuffer_vec4_t_0
{
    vec4 _data[];
} result_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    result_0._data[0] = vec4(1.0, 2.0, 3.0, 4.0) * mat4x4(push_0.view_0[0U], push_0.view_0[1U], push_0.view_0[2U], push_0.view_0[3U]) + push_0.view_0[gl_GlobalInvocationID.x];
    result_0._data[1] = vec4(vec4(1.0, 2.0, 3.0, 4.0) * mat3x4(push_0.rows_0[0U], push_0.rows_0[1U], push_0.rows_0[2U]), push_0.rows_0[1][gl_GlobalInvocationID.y]);
    result_0._data[2] = vec4(vec4(1.0, 2.0, 3.0, 4.0) * transpose(mat4x3(push_0.columns_0[0U], push_0.columns_0[1U], push_0.columns_0[2U], push_0.columns_0[3U])), push_0.columns_0[gl_GlobalInvocationID.y].y);
    result_0._data[3] = vec4(vec2(1.0, 2.0) * mat2x2(push_0.turn_0[0U], push_0.turn_0[1U]), vec2(push_0.steps_0[1]));
    result_0._data[4] = push_0.weights_0[1] + push_0.weights_0[gl_GlobalInvocationID.x] + push_0.planes_0[gl_GlobalInvocationID.y];
    result_0._data[5] = vec4(push_0.lights_0[1].color_0, push_0.lights_0[gl_GlobalInvocationID.x].falloff_0[gl_GlobalInvocationID.y]);
}
