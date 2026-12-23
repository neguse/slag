#version 450
#extension GL_ARB_post_depth_coverage : require
#extension GL_KHR_shader_subgroup_vote : require
#extension GL_EXT_shader_quad_control : require
#extension GL_EXT_maximal_reconvergence : require

layout(location = 0) in float x_0;

layout(location = 0) out vec4 color_0;

layout(post_depth_coverage) in;
layout(quad_derivatives) in;
layout(full_quads) in;
[[maximally_reconverges]]
void main()
{
    color_0 = vec4(subgroupQuadAny(x_0 > 0.5) ? x_0 : 0.0);
}
