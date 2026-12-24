#version 460
#extension GL_EXT_ray_tracing : require
#extension GL_NV_shader_invocation_reorder : require

struct Ball_0
{
    vec3 normal_0;
};

layout(location = 0) hitObjectAttributeNV
Ball_0 attributes_0;

struct Path_0
{
    vec4 color_0;
};

layout(location = 0) rayPayloadEXT
Path_0 payload_0;

layout(location = 1) hitObjectAttributeNV
vec2 attributes_1;

layout(binding = 0)
uniform accelerationStructureEXT scene_0;

layout(std430, binding = 1) buffer StructuredBuffer_vec4_t_0
{
    vec4 _data[];
} results_0;

void main()
{
    hitObjectNV hit_0;
    attributes_0 = Ball_0(vec3(1.0));
    hitObjectRecordHitNV(hit_0, scene_0, int(1U), int(3U), int(2U), 4U, 5U, 6U, vec3(0.0), 0.0099999997764825821, vec3(1.0), 100.0, 0);
    payload_0 = Path_0(vec4(0.0));
    hitObjectExecuteShaderNV(hit_0, 0);
    Path_0 _S1 = payload_0;
    attributes_1 = vec2(1.0);
    hitObjectRecordHitWithIndexNV(hit_0, scene_0, int(1U), int(3U), int(2U), 4U, 9U, vec3(0.0), 0.0099999997764825821, vec3(1.0), 100.0, 1);
    payload_0 = _S1;
    hitObjectExecuteShaderNV(hit_0, 0);
    Path_0 _S2 = payload_0;
    hitObjectRecordMissNV(hit_0, 1U, vec3(0.0), 0.0099999997764825821, vec3(1.0), 100.0);
    payload_0 = _S2;
    hitObjectExecuteShaderNV(hit_0, 0);
    results_0._data[0] = payload_0.color_0;
}

#version 460
#extension GL_EXT_ray_tracing : require
#extension GL_NV_shader_invocation_reorder : require
#extension GL_NV_ray_tracing_motion_blur : require

struct Ball_0
{
    vec3 normal_0;
};

layout(location = 0) hitObjectAttributeNV
Ball_0 attributes_0;

struct Path_0
{
    vec4 color_0;
};

layout(location = 0) rayPayloadEXT
Path_0 payload_0;

layout(binding = 0)
uniform accelerationStructureEXT scene_0;

layout(std430, binding = 1) buffer StructuredBuffer_vec4_t_0
{
    vec4 _data[];
} results_0;

void main()
{
    hitObjectNV hit_0;
    payload_0 = Path_0(vec4(0.0));
    hitObjectTraceRayMotionNV(hit_0, scene_0, 0U, 255U, 0U, 1U, 0U, vec3(0.0), 0.0099999997764825821, vec3(1.0), 100.0, 0.5, 0);
    Path_0 _S1 = payload_0;
    results_0._data[0] = vec4(hitObjectGetCurrentTimeNV(hit_0));
    attributes_0 = Ball_0(vec3(1.0));
    hitObjectRecordHitMotionNV(hit_0, scene_0, int(1U), int(3U), int(2U), 4U, 5U, 6U, vec3(0.0), 0.0099999997764825821, vec3(1.0), 100.0, 0.25, 0);
    reorderThreadNV(hit_0);
    attributes_0 = Ball_0(vec3(1.0));
    hitObjectRecordHitWithIndexMotionNV(hit_0, scene_0, int(1U), int(3U), int(2U), 4U, 9U, vec3(0.0), 0.0099999997764825821, vec3(1.0), 100.0, 0.75, 0);
    payload_0 = _S1;
    hitObjectExecuteShaderNV(hit_0, 0);
    Path_0 _S2 = payload_0;
    hitObjectRecordMissMotionNV(hit_0, 1U, vec3(0.0), 0.0099999997764825821, vec3(1.0), 100.0, 0.5);
    payload_0 = _S2;
    hitObjectExecuteShaderNV(hit_0, 0);
    results_0._data[1] = payload_0.color_0;
}
