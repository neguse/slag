#version 460
#extension GL_EXT_ray_tracing : require
#extension GL_EXT_ray_query : require

layout(binding = 0)
uniform accelerationStructureEXT scene_0;

layout(std430, binding = 1) buffer StructuredBuffer_float_t_0
{
    float _data[];
} results_0;

struct RayDesc_0
{
    vec3 Origin_0;
    float TMin_0;
    vec3 Direction_0;
    float TMax_0;
};

RayDesc_0 ray_0()
{
    return RayDesc_0(vec3(0.0), 0.0, vec3(0.0, 0.0, 1.0), 100.0);
}

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    rayQueryEXT query_0;
    RayDesc_0 ray_1 = ray_0();
    rayQueryInitializeEXT(query_0, scene_0, gl_GlobalInvocationID.x | 1024U, 255U, ray_1.Origin_0, ray_1.TMin_0, ray_1.Direction_0, ray_1.TMax_0);
    rayQueryProceedEXT(query_0);
    results_0._data[0] = rayQueryGetIntersectionTEXT(query_0, true);
}

#version 460
#extension GL_EXT_ray_tracing : require
#extension GL_EXT_ray_flags_primitive_culling : require
layout(primitive_culling);

struct Payload_0
{
    float distance_0;
};

layout(location = 0) rayPayloadEXT
Payload_0 payload_0;

layout(binding = 0)
uniform accelerationStructureEXT scene_0;

layout(std430, binding = 1) buffer StructuredBuffer_float_t_0
{
    float _data[];
} results_0;

struct RayDesc_0
{
    vec3 Origin_0;
    float TMin_0;
    vec3 Direction_0;
    float TMax_0;
};

RayDesc_0 ray_0()
{
    return RayDesc_0(vec3(0.0), 0.0, vec3(0.0, 0.0, 1.0), 100.0);
}

void main()
{
    RayDesc_0 Ray_0 = ray_0();
    payload_0 = Payload_0(0.0);
    traceRayEXT(scene_0, 256U, 255U, 0U, 0U, 0U, Ray_0.Origin_0, Ray_0.TMin_0, Ray_0.Direction_0, Ray_0.TMax_0, 0);
    results_0._data[1] = payload_0.distance_0;
}
