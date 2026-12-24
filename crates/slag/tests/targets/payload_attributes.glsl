#version 460
#extension GL_EXT_ray_tracing : require
#extension GL_EXT_shader_invocation_reorder : require

struct Payload_0
{
    vec4 color_0;
};

layout(location = 1) rayPayloadEXT
Payload_0 first_0;

layout(location = 0) rayPayloadEXT
Payload_0 second_0;

layout(location = 3) callableDataEXT
Payload_0 called_0;

struct Corner_0
{
    vec2 at_0;
};

layout(location = 2) hitObjectAttributeEXT
Corner_0 corner_0;

layout(location = 2) rayPayloadEXT
Payload_0 payload_0;

layout(location = 0) callableDataEXT
Payload_0 data_0;

struct DummyCallablePayload_0
{
    uint _slang_dummy_0;
};

layout(location = 1) callableDataEXT
DummyCallablePayload_0 data_1;

layout(binding = 0)
uniform accelerationStructureEXT scene_0;

layout(std430, binding = 1) buffer StructuredBuffer_vec4_t_0
{
    vec4 _data[];
} seen_0;

void main()
{
    payload_0 = first_0;
    traceRayEXT(scene_0, 0U, 255U, 0U, 1U, 0U, vec3(0.0), 0.0, vec3(0.0, 0.0, 1.0), 100.0, 2);
    first_0 = payload_0;
    payload_0 = second_0;
    traceRayEXT(scene_0, 0U, 255U, 0U, 1U, 1U, vec3(0.0), 0.0, vec3(0.0, 0.0, 1.0), 100.0, 2);
    second_0 = payload_0;
    data_0 = called_0;
    executeCallableEXT(0U, 0);
    called_0 = data_0;
    executeCallableEXT(1U, 1);
    corner_0.at_0 = first_0.color_0.xy;
    seen_0._data[0] = first_0.color_0 + second_0.color_0 + called_0.color_0 + corner_0.at_0.xyxy;
}
