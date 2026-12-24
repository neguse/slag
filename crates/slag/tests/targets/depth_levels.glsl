#version 450
#extension GL_EXT_samplerless_texture_functions : require

layout(location = 0)
in vec3 at_0;

layout(location = 0)
out vec4 entryPointParam_shade_0;

layout(binding = 0)
uniform texture2D depths_0;

layout(binding = 1)
uniform texture2D shadows_0;

layout(binding = 2)
uniform sampler2DShadow both_0;

layout(binding = 3)
uniform sampler plain_0;

layout(binding = 4)
uniform samplerShadow comparing_0;

void _Texture_GetDimensions_0(uint mipLevel_0, out uint width_0, out uint height_0, out uint numberOfLevels_0)
{
    uvec2 size_0 = uvec2(textureSize(shadows_0, int(mipLevel_0)));
    width_0 = size_0.x;
    height_0 = size_0.y;
    numberOfLevels_0 = uint(textureQueryLevels(shadows_0));
}

void main()
{
    float compared_0 = texture(sampler2DShadow(depths_0, comparing_0), at_0.xyz) + texture(sampler2DShadow(shadows_0, comparing_0), at_0.xyz);
    float together_0 = texture(both_0, at_0.xyz);
    float level_0 = textureQueryLod(sampler2D(shadows_0, plain_0), at_0.xy).x;
    uint width_1;
    uint height_1;
    uint levels_0;
    _Texture_GetDimensions_0(0U, width_1, height_1, levels_0);
    entryPointParam_shade_0 = vec4(compared_0, together_0, level_0, float(levels_0));
}
