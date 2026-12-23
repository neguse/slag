#version 460
#extension GL_EXT_ray_tracing : require
#extension GL_NV_shader_invocation_reorder : require

layout(location = 0) rayPayloadEXT
vec4 near_0;

layout(location = 0) hitObjectAttributeNV
vec2 at_0;

layout(location = 3) hitObjectAttributeNV
vec3 made_0;

layout(binding = 0) uniform accelerationStructureEXT scene_0;

layout(std430, binding = 1) buffer block_SLANG_ParameterGroup_B_0
{
    vec4 o_0[];
} B_0;

void main()
{
    hitObjectNV h_0;
    hitObjectTraceRayNV(h_0, scene_0, 0U, 255U, 0U, 0U, 0U, vec3(0.0), 0.10000000149011612, vec3(0.0, 0.0, 1.0), 10.0, 0);
    hitObjectGetAttributesNV(h_0, 0);
    B_0.o_0[0] = vec4(at_0, float(hitObjectIsHitNV(h_0) ? 1 : 0), 0.0);
    made_0 = vec3(at_0, 1.0);
    hitObjectRecordHitNV(h_0, scene_0, int(1U), int(2U), int(3U), 254U, 4U, 5U, vec3(0.0), 0.10000000149011612, vec3(0.0, 0.0, 1.0), 10.0, 3);
    reorderThreadNV(h_0);
    hitObjectExecuteShaderNV(h_0, 0);
    hitObjectRecordHitWithIndexNV(h_0, scene_0, int(1U), int(2U), int(3U), 254U, 6U, vec3(0.0), 0.10000000149011612, vec3(0.0, 0.0, 1.0), 10.0, 0);
    hitObjectRecordMissNV(h_0, 1U, vec3(0.0), 0.10000000149011612, vec3(1.0), 2.0);
    hitObjectExecuteShaderNV(h_0, 0);
    hitObjectRecordEmptyNV(h_0);
    B_0.o_0[1] = near_0 + float(int(uint(hitObjectGetPrimitiveIndexNV(h_0))));
}
