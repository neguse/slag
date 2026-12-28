#version 450

layout(location = 0)
in vec2 uv_0;

flat layout(location = 1)
in ivec4 offset_0;

layout(location = 0)
out vec4 entryPointParam_shade_0;

layout(binding = 0)
uniform texture2D image_0;

layout(binding = 1)
uniform texture2DArray images_0;

layout(binding = 2)
uniform texture2D depths_0;

layout(binding = 3)
uniform sampler smooth_0;

layout(binding = 4)
uniform samplerShadow nearer_0;

void main()
{
    entryPointParam_shade_0 = textureGatherOffset(sampler2D(image_0, smooth_0), uv_0, offset_0.xy, 1) + textureGatherOffset(sampler2DArray(images_0, smooth_0), vec3(uv_0, 1.0), offset_0.zw) + textureGatherOffset(sampler2DShadow(depths_0, nearer_0), uv_0, 0.5, offset_0.yz);
}
