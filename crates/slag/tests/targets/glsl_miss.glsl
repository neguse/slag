#version 460
#extension GL_EXT_ray_tracing : require

layout(location = 0) rayPayloadInEXT
vec3 color_0;

void main()
{
    color_0 = gl_WorldRayDirectionEXT;
}
