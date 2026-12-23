#version 460
#extension GL_EXT_ray_tracing : require

layout(location = 0) callableDataInEXT
vec3 data_0;

uvec3 get_0()
{
    return gl_LaunchIDEXT;
}

void main()
{
    data_0 = data_0 * 2.0 + vec3(get_0());
}
