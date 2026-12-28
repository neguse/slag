#version 450
#extension GL_EXT_samplerless_texture_functions : require

layout(location = 0)
in vec2 uv_0;

layout(location = 0)
out vec4 entryPointParam_blur_0;

layout(binding = 0)
uniform texture2D image_0;

layout(binding = 1)
uniform texture2DArray images_0;

layout(binding = 2)
uniform sampler smooth_0;

void main()
{
    vec4 sum_0 = 0.0 + textureLodOffset(sampler2D(image_0, smooth_0), uv_0, 0.0, ivec2(-1, 0)) + textureLodOffset(sampler2D(image_0, smooth_0), uv_0, 0.0, ivec2(1, 0)) + textureLodOffset(sampler2D(image_0, smooth_0), uv_0, 0.0, ivec2(0, -1)) + textureLodOffset(sampler2D(image_0, smooth_0), uv_0, 0.0, ivec2(0, 1));
    vec4 sum_1 = sum_0 + textureLodOffset(sampler2DArray(images_0, smooth_0), vec3(uv_0, 0.0), 0.0, ivec2(-1)).x * 0.25 + textureLodOffset(sampler2DArray(images_0, smooth_0), vec3(uv_0, 1.0), 0.0, ivec2(0)).x * 0.5 + textureLodOffset(sampler2DArray(images_0, smooth_0), vec3(uv_0, 2.0), 0.0, ivec2(1)).x * 0.25;
    ivec2 _S1 = ivec2(gl_FragCoord.xy);
    entryPointParam_blur_0 = sum_1 + texelFetchOffset(image_0, _S1, 0, ivec2(2, 3)) + texelFetchOffset(image_0, _S1, 0, ivec2(-2, -3));
}
