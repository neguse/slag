#version 450
#extension GL_EXT_samplerless_texture_functions : require

vec4 pick(texture2D images_0[2], uint i_0, uvec2 at_0)
{
    return texelFetch(images_0[i_0], ivec2(at_0), 0);
}

vec4 page(texture2D atlas_pages_0[3], sampler atlas_smooth_0, float atlas_scale_0, uint i_1, vec2 at_1)
{
    return textureLod(sampler2D(atlas_pages_0[i_1], atlas_smooth_0), at_1, 0.0) * atlas_scale_0;
}

float shadow(texture2D depth_0, samplerShadow compared_0[2], uint i_2, vec3 at_2)
{
    return textureLod(sampler2DShadow(depth_0, compared_0[i_2]), at_2.xyz, 0.0);
}
