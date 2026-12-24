#version 460
#extension GL_EXT_ray_tracing : require

struct DummyRayPayload_0
{
    uint _slang_dummy_0;
};

layout(location = 0) rayPayloadEXT
DummyRayPayload_0 payload_0;

struct Hit_0
{
    float distance_0;
};

layout(location = 1) rayPayloadEXT
Hit_0 payload_1;

struct DummyCallablePayload_0
{
    uint _slang_dummy_1;
};

layout(location = 0) callableDataEXT
DummyCallablePayload_0 data_0;

layout(binding = 0)
uniform accelerationStructureEXT scene_0;

layout(std430, binding = 1) buffer StructuredBuffer_float_t_0
{
    float _data[];
} result_0;

struct RayDesc_0
{
    vec3 Origin_0;
    float TMin_0;
    vec3 Direction_0;
    float TMax_0;
};

void follow_0(RayDesc_0 ray_0)
{
    traceRayEXT(scene_0, 0U, 255U, 0U, 0U, 0U, ray_0.Origin_0, ray_0.TMin_0, ray_0.Direction_0, ray_0.TMax_0, 0);
}

void main()
{
    follow_0(RayDesc_0(vec3(0.0), 0.0, vec3(0.0, 0.0, 1.0), 100.0));
    traceRayEXT(scene_0, 0U, 255U, 1U, 0U, 1U, vec3(0.0), 0.0, vec3(0.0, 0.0, 1.0), 100.0, 0);
    traceRayEXT(scene_0, 0U, 255U, 2U, 0U, 2U, vec3(0.0), 0.0, vec3(0.0, 0.0, 1.0), 100.0, 0);
    payload_1 = Hit_0(1.0);
    traceRayEXT(scene_0, 0U, 255U, 3U, 0U, 3U, vec3(0.0), 0.0, vec3(0.0, 0.0, 1.0), 100.0, 1);
    Hit_0 _S1 = payload_1;
    executeCallableEXT(4U, 0);
    result_0._data[0] = _S1.distance_0;
}

#version 460
#extension GL_EXT_ray_tracing : require

struct DummyRayPayload_0
{
    uint _slang_dummy_0;
};

rayPayloadInEXT
DummyRayPayload_0 payload_0;

layout(std430, binding = 1) buffer StructuredBuffer_float_t_0
{
    float _data[];
} result_0;

void main()
{
    result_0._data[1] = 1.0;
}
