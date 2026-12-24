#version 450
#extension GL_EXT_samplerless_texture_functions : require

layout(location = 0)
in vec2 uv_0;

layout(location = 1)
in vec3 direction_0;

layout(location = 2)
in vec3 light_0;

flat layout(location = 3)
in uint layer_0;

layout(location = 0)
out vec4 entryPointParam_fragment_main_0;

struct Material_0
{
    vec4 tint_0;
};

layout(binding = 0, set = 1)
layout(std140) uniform block_Material_0
{
    vec4 tint_0;
} material_0;

layout(binding = 1, set = 1)
uniform sampler2D material_albedo_0;

layout(binding = 2, set = 1)
uniform sampler2D material_layers_color_0[2];

layout(binding = 3, set = 1)
uniform texture2D material_layers_mask_0[2];

layout(binding = 4, set = 1)
uniform sampler material_nearest_0;

layout(binding = 0)
uniform sampler2DShadow shadows_0;

layout(binding = 1)
uniform samplerCube sky_0;

vec4 Material_blend_0(vec2 uv_1, uint i_0)
{
    return mix(texture(material_albedo_0, uv_1) * material_0.tint_0, texture(material_layers_color_0[i_0], uv_1), vec4(texture(sampler2D(material_layers_mask_0[i_0], material_nearest_0), uv_1).x));
}

void _Texture_GetDimensions_0(uint mipLevel_0, out uint width_0, out uint height_0, out uint numberOfLevels_0)
{
    uvec2 size_0 = uvec2(textureSize(sky_0, int(mipLevel_0)));
    width_0 = size_0.x;
    height_0 = size_0.y;
    numberOfLevels_0 = uint(textureQueryLevels(sky_0));
}

vec3 reflected_0(vec3 direction_1, float roughness_0)
{
    uint width_1;
    uint height_1;
    uint levels_0;
    _Texture_GetDimensions_0(0U, width_1, height_1, levels_0);
    return textureLod(sky_0, direction_1, roughness_0 * float(levels_0)).xyz;
}

void main()
{
    vec4 base_0 = Material_blend_0(uv_0, layer_0);
    vec3 _S1 = base_0.xyz * texture(shadows_0, light_0.xyz);
    vec3 _S2 = reflected_0(direction_0, 0.5);
    entryPointParam_fragment_main_0 = vec4(_S1 + _S2, base_0.w);
}
