#version 450
#extension GL_EXT_samplerless_texture_functions : require

struct Clock_0
{
    float time_0;
    float speed_0;
};

struct SLANG_ParameterGroup_Frame_0
{
    vec4 view_0[4];
    Clock_0 clock_0;
};

layout(std140, binding = 0) uniform block_SLANG_ParameterGroup_Frame_0
{
    vec4 view_0[4];
    Clock_0 clock_0;
} Frame_0;

struct SLANG_ParameterGroup_Light_0
{
    vec3 direction_0;
    float power_0;
};

layout(std140, binding = 3) uniform block_SLANG_ParameterGroup_Light_0
{
    vec3 direction_0;
    float power_0;
} light_0;

struct SLANG_ParameterGroup_Table_0
{
    vec4 rows_0[4];
    int count_0;
};

layout(std140, binding = 1) uniform block_SLANG_ParameterGroup_Table_0
{
    vec4 rows_0[4];
    int count_0;
} Table_0;

struct Entry_0
{
    vec3 color_0;
    float weight_0;
};

layout(std140, binding = 2) uniform block_Entry_0
{
    vec3 color_0;
    float weight_0;
} entry_0;

layout(std430, binding = 4) buffer StructuredBuffer_vec4_0
{
    vec4 _data[];
} result_0;

struct SLANG_ParameterGroup_Shadow_0
{
    float bias_0;
};

layout(std140, binding = 5) uniform block_SLANG_ParameterGroup_Shadow_0
{
    float bias_0;
} Shadow_0;

layout(binding = 6) uniform texture2D Shadow_depths_0;

struct Clock_1
{
    float time_1;
    float speed_1;
};

struct SLANG_ParameterGroup_Frame_1
{
    mat4x4 view_1;
    Clock_1 clock_1;
};

struct SLANG_ParameterGroup_Light_1
{
    vec3 direction_1;
    float power_1;
};

float now_0(SLANG_ParameterGroup_Frame_1 this_0)
{
    return this_0.clock_1.time_1 * this_0.clock_1.speed_1;
}

vec3 towards_0(SLANG_ParameterGroup_Light_1 this_1, float amount_0)
{
    return this_1.direction_1 * (this_1.power_1 * amount_0);
}

float get_0(uvec2 location_0)
{
    return texelFetch(Shadow_depths_0, ivec2(location_0), 0).x;
}

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    vec4 v_0 = Table_0.rows_0[gl_GlobalInvocationID.x % 4U] * mat4x4(Frame_0.view_0[0U], Frame_0.view_0[1U], Frame_0.view_0[2U], Frame_0.view_0[3U]) * now_0(SLANG_ParameterGroup_Frame_1(mat4x4(Frame_0.view_0[0U], Frame_0.view_0[1U], Frame_0.view_0[2U], Frame_0.view_0[3U]), Clock_1(Frame_0.clock_0.time_0, Frame_0.clock_0.speed_0)));
    result_0._data[gl_GlobalInvocationID.x] = vec4(v_0.xyz + (towards_0(SLANG_ParameterGroup_Light_1(light_0.direction_0, light_0.power_0), 2.0) + entry_0.color_0 * entry_0.weight_0), Shadow_0.bias_0 + get_0(gl_GlobalInvocationID.xy) + float(Table_0.count_0));
}
