#version 460
#extension GL_EXT_ray_tracing : require

layout(location = 0) rayPayloadInEXT
vec3 color_0;

vec3 get_0()
{
    return gl_WorldRayDirectionEXT;
}

void main()
{
    color_0 = get_0();
}
