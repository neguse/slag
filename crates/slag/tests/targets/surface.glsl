#version 450
#extension GL_ARB_shader_draw_parameters : require

layout(location = 0)
in vec3 position_0;

layout(location = 1)
in vec3 normal_0;

layout(location = 2)
in vec2 uv_0;

layout(location = 0)
out vec3 entryPointParam_vertex_main_normal_0;

layout(location = 1)
out vec2 entryPointParam_vertex_main_uv_0;

flat layout(location = 2)
out uint entryPointParam_vertex_main_material_0;

struct Light_0
{
    vec3 direction_0;
    float strength_0;
    vec3 color_0;
};

struct SLANG_ParameterGroup_Frame_0
{
    vec4 view_projection_0[4];
    Light_0 lights_0[2];
    int light_count_0;
};

layout(binding = 0)
layout(std140) uniform block_SLANG_ParameterGroup_Frame_0
{
    vec4 view_projection_0[4];
    Light_0 lights_0[2];
    int light_count_0;
} Frame_0;

void main()
{
    uint o_0 = (uint(gl_InstanceIndex) - uint(gl_BaseInstanceARB)) % 4U;
    gl_Position = vec4(position_0, 1.0) * mat4x4(Frame_0.view_projection_0[0U], Frame_0.view_projection_0[1U], Frame_0.view_projection_0[2U], Frame_0.view_projection_0[3U]);
    entryPointParam_vertex_main_normal_0 = normal_0;
    entryPointParam_vertex_main_uv_0 = uv_0;
    entryPointParam_vertex_main_material_0 = o_0;
}

#version 450

layout(location = 0)
in vec3 i_normal_0;

layout(location = 1)
in vec2 i_uv_0;

flat layout(location = 2)
in uint i_material_0;

layout(location = 0)
out vec4 entryPointParam_fragment_main_0;

struct Light_0
{
    vec3 direction_0;
    float strength_0;
    vec3 color_0;
};

struct SLANG_ParameterGroup_Frame_0
{
    vec4 view_projection_0[4];
    Light_0 lights_0[2];
    int light_count_0;
};

layout(binding = 0)
layout(std140) uniform block_SLANG_ParameterGroup_Frame_0
{
    vec4 view_projection_0[4];
    Light_0 lights_0[2];
    int light_count_0;
} Frame_0;

layout(binding = 1)
uniform texture2D albedo_0;

layout(binding = 2)
uniform sampler linear_sampler_0;

struct Light_1
{
    vec3 direction_1;
    float strength_1;
    vec3 color_1;
};

vec3 shade_0(Light_1 light_0, vec3 normal_0)
{
    return light_0.color_1 * (max(dot(normal_0, -light_0.direction_1), 0.0) * light_0.strength_1);
}

void main()
{
    vec3 _S1;
    if(gl_FrontFacing)
    {
        _S1 = i_normal_0;
    }
    else
    {
        _S1 = -i_normal_0;
    }
    vec3 normal_1 = normalize(_S1);
    vec4 base_0 = texture(sampler2D(albedo_0, linear_sampler_0), i_uv_0);
    if(base_0.w < 0.5)
    {
        discard;
    }
    vec3 sum_0 = vec3(0.05000000074505806);
    int n_0 = 0;
    for(;;)
    {
        if(!(n_0 < Frame_0.light_count_0))
        {
            break;
        }
        sum_0 = sum_0 + shade_0(Light_1(Frame_0.lights_0[n_0].direction_0, Frame_0.lights_0[n_0].strength_0, Frame_0.lights_0[n_0].color_0), normal_1);
        n_0 = n_0 + 1;
    }
    entryPointParam_fragment_main_0 = vec4(base_0.xyz * sum_0, i_material_0 == 0U ? 1.0 : 0.5);
}
