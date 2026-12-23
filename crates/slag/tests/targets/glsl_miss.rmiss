// targets: spirv glsl hlsl
#version 460
#extension GL_EXT_ray_tracing : require
// A shader can have only one of these, and the second one does not count because nothing uses it.
layout(location = 0) rayPayloadInEXT vec3 color;
layout(location = 1) rayPayloadInEXT float unused;

void main()
{
    color = gl_WorldRayDirectionEXT;
}
