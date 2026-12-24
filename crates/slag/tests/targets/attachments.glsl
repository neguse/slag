#version 450
#extension GL_EXT_samplerless_texture_functions : require

layout(location = 0)
in vec2 uv_0;

layout(location = 0)
out vec4 entryPointParam_resolve_0;

layout(input_attachment_index = 3)
layout(binding = 0)
uniform isubpassInput ids_0;

layout(input_attachment_index = 2)
layout(binding = 1)
uniform subpassInput depths_0;

layout(input_attachment_index = 1)
layout(binding = 2)
uniform subpassInput albedo_0;

layout(binding = 3)
uniform texture2D tints_0;

vec3 read_0(float scale_0)
{
    return subpassLoad(albedo_0).xyz * scale_0;
}

vec2 both_0(vec2 more_0)
{
    return more_0 + subpassLoad(depths_0).x;
}

void main()
{
    ivec4 id_0 = subpassLoad(ids_0);
    entryPointParam_resolve_0 = vec4(read_0(uv_0.x), float(id_0.y)) + texelFetch(tints_0, ivec2(gl_FragCoord.xy), id_0.x) + both_0(uv_0).xyxy;
}
