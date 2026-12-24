#version 460
#extension GL_EXT_ray_tracing : require

layout(location = 0) callableDataInEXT
vec3 data_0;

void main()
{
    data_0 = data_0 * 2.0 + vec3(gl_LaunchIDEXT);
}
