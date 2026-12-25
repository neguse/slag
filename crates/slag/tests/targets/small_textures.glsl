#version 450
#extension GL_EXT_samplerless_texture_functions : require
#extension GL_EXT_shader_explicit_arithmetic_types_int16 : require
#extension GL_EXT_shader_16bit_storage : require
#extension GL_EXT_shader_explicit_arithmetic_types_int8 : require
#extension GL_EXT_shader_8bit_storage : require
#extension GL_EXT_shader_explicit_arithmetic_types_float16 : require

layout(binding = 0)
uniform utexture2D colors_0;

layout(binding = 1)
uniform itexture2D heights_0;

layout(binding = 2)
uniform utexture2D bytes_0;

layout(binding = 3)
uniform texture2D halves_0;

layout(rg16ui)
layout(binding = 4)
uniform uimage2D pairs_0;

layout(rgba8ui)
layout(binding = 5)
uniform uimage2D image_0;

layout(binding = 6)
uniform sampler smooth_0;

layout(std430, binding = 7) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} result_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    ivec3 _S1 = ivec3(gl_GlobalInvocationID);
    u16vec4 color_0 = u16vec4(texelFetch(colors_0, _S1.xy, _S1.z)) + u16vec4(textureGather(usampler2D(colors_0, smooth_0), vec2(0.0)));
    int16_t height_0 = int16_t(textureLod(isampler2D(heights_0, smooth_0), vec2(0.0), 0.0).x);
    i16vec4 around_0 = i16vec4(textureGather(isampler2D(heights_0, smooth_0), vec2(0.0)));
    u16vec2 pair_0 = u16vec2(imageLoad(pairs_0, ivec2(gl_GlobalInvocationID.xy)).xy);
    imageStore(pairs_0, ivec2(gl_GlobalInvocationID.xy), uvec4(uvec2(pair_0 + color_0.xy), 0U, 0U));
    u8vec4 texel_0 = u8vec4(imageLoad(image_0, ivec2(gl_GlobalInvocationID.xy)));
    ivec3 _S2 = ivec3(gl_GlobalInvocationID);
    imageStore(image_0, ivec2(gl_GlobalInvocationID.xy), uvec4(texel_0 + u8vec4(texelFetch(bytes_0, _S2.xy, _S2.z))));
    uvec4 _S3 = uvec4(color_0) + uvec4(ivec4(around_0) + int(height_0)) + uvec4(texel_0) + uint(pair_0.x);
    result_0._data[0] = _S3.x * uvec4(1U).x + _S3.y * uvec4(1U).y + _S3.z * uvec4(1U).z + _S3.w * uvec4(1U).w;
    result_0._data[1] = uint(f16vec4(textureGather(sampler2D(halves_0, smooth_0), vec2(0.0))).x);
}
