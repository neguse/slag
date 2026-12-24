#version 460
#extension GL_EXT_ray_tracing : require

struct Path_0
{
    vec3 color_0;
    float far_0;
};

layout(location = 0) rayPayloadEXT
Path_0 path_0;

layout(location = 2) rayPayloadEXT
bool shadowed_0;

layout(location = 1) callableDataEXT
vec4 data_0;

layout(location = 1) rayPayloadEXT
vec4 payload_0;

layout(binding = 0) uniform accelerationStructureEXT scene_0;

layout(rgba8, binding = 1) uniform writeonly image2D image_0;

uvec3 get_0()
{
    return gl_LaunchIDEXT;
}

void trace_0(vec3 from_0, uint flags_0)
{
    traceRayEXT(scene_0, flags_0, 255U, 0U, 0U, 0U, from_0, 0.0010000000474974513, vec3(0.0, 0.0, 1.0), 1000.0, 0);
}

bool shadow_0(vec3 at_0)
{
    shadowed_0 = true;
    traceRayEXT(scene_0, 12U, 255U, 0U, 0U, 0U, at_0, 0.0010000000474974513, vec3(0.0, 0.0, 1.0), 1000.0, 2);
    return shadowed_0;
}

uvec3 get_1()
{
    return gl_LaunchSizeEXT;
}

void main()
{
    path_0.far_0 = 5.0;
    trace_0(vec3(get_0()), 1U);
    bool _S1 = shadow_0(path_0.color_0);
    if(_S1)
    {
        path_0.color_0 = path_0.color_0 * 0.5;
    }
    payload_0 = vec4(1.0);
    traceRayEXT(scene_0, 0U, 255U, 0U, 0U, 0U, vec3(0.0), 0.0, vec3(1.0), 1.0, 1);
    data_0 = vec4(path_0.color_0, path_0.far_0) + payload_0;
    executeCallableEXT(3U, 1);
    imageStore(image_0, ivec2(get_0().xy), data_0 / vec4(vec3(get_1()), 1.0));
}
