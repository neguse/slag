#version 460
#extension GL_EXT_ray_tracing : require
#extension GL_EXT_shader_invocation_reorder : require
#extension GL_EXT_buffer_reference_uvec2 : require

layout(location = 0) rayPayloadEXT
vec4 near_0;

layout(location = 1) rayPayloadEXT
float far_0;

layout(location = 0) hitObjectAttributeEXT
vec2 attributes_0;

layout(binding = 0) uniform accelerationStructureEXT scene_0;

layout(std430, binding = 1) buffer block_SLANG_ParameterGroup_B_0
{
    vec4 o_0[];
} B_0;

void main()
{
    hitObjectEXT h_0;
    hitObjectTraceRayEXT(h_0, scene_0, 0U, 255U, 0U, 0U, 0U, vec3(0.0), 0.10000000149011612, vec3(0.0, 0.0, 1.0), 10.0, 0);
    hitObjectGetAttributesEXT(h_0, 0);
    vec2 attributes_1 = attributes_0;
    if(hitObjectIsHitEXT(h_0))
    {
        B_0.o_0[0] = vec4(hitObjectGetObjectToWorldEXT(h_0) * vec4(1.0), float(int(uint(hitObjectGetInstanceIdEXT(h_0)))));
    }
    if(hitObjectIsMissEXT(h_0))
    {
        B_0.o_0[0] = vec4(hitObjectGetWorldRayOriginEXT(h_0) + hitObjectGetWorldRayDirectionEXT(h_0) * hitObjectGetRayTMaxEXT(h_0), hitObjectGetRayTMinEXT(h_0));
    }
    if(hitObjectIsEmptyEXT(h_0))
    {
        B_0.o_0[0] = vec4(float(uint(hitObjectGetHitKindEXT(h_0))), float(int(uint(hitObjectGetPrimitiveIndexEXT(h_0)))), float(int(uint(hitObjectGetGeometryIndexEXT(h_0)))), float(int(uint(hitObjectGetInstanceCustomIndexEXT(h_0)))));
    }
    mat4x3 _S1 = hitObjectGetWorldToObjectEXT(h_0);
    B_0.o_0[1] = vec4(hitObjectGetObjectRayOriginEXT(h_0) + hitObjectGetObjectRayDirectionEXT(h_0), 1.0) * _S1[0].x + vec4(vec2(hitObjectGetShaderRecordBufferHandleEXT(h_0)), float(uint(hitObjectGetShaderBindingTableRecordIndexEXT(h_0))), float(uint(hitObjectGetRayFlagsEXT(h_0))));
    hitObjectSetShaderBindingTableRecordIndexEXT(h_0, 3U);
    reorderThreadEXT(h_0, 1U, 2U);
    far_0 = attributes_1.x;
    hitObjectExecuteShaderEXT(h_0, 1);
    hitObjectRecordMissEXT(h_0, 0U, 1U, vec3(0.0), 0.10000000149011612, vec3(1.0), 2.0);
    reorderThreadEXT(h_0);
    hitObjectExecuteShaderEXT(h_0, 0);
    hitObjectRecordEmptyEXT(h_0);
    reorderThreadEXT(h_0);
    reorderThreadEXT(1U, 2U);
    hitObjectTraceRayEXT(h_0, scene_0, 0U, 255U, 0U, 0U, 0U, vec3(0.0), 0.10000000149011612, vec3(0.0, 0.0, 1.0), 10.0, 1);
    reorderThreadEXT(h_0, 2U, 3U);
    hitObjectExecuteShaderEXT(h_0, 1);
    if(hitObjectIsHitEXT(h_0))
    {
        B_0.o_0[2] = vec4(hitObjectGetObjectToWorldEXT(h_0) * vec4(1.0), float(int(uint(hitObjectGetInstanceIdEXT(h_0)))));
    }
    if(hitObjectIsMissEXT(h_0))
    {
        B_0.o_0[2] = vec4(hitObjectGetWorldRayOriginEXT(h_0) + hitObjectGetWorldRayDirectionEXT(h_0) * hitObjectGetRayTMaxEXT(h_0), hitObjectGetRayTMinEXT(h_0));
    }
    if(hitObjectIsEmptyEXT(h_0))
    {
        B_0.o_0[2] = vec4(float(uint(hitObjectGetHitKindEXT(h_0))), float(int(uint(hitObjectGetPrimitiveIndexEXT(h_0)))), float(int(uint(hitObjectGetGeometryIndexEXT(h_0)))), float(int(uint(hitObjectGetInstanceCustomIndexEXT(h_0)))));
    }
    mat4x3 _S2 = hitObjectGetWorldToObjectEXT(h_0);
    B_0.o_0[3] = vec4(hitObjectGetObjectRayOriginEXT(h_0) + hitObjectGetObjectRayDirectionEXT(h_0), 1.0) * _S2[0].x + vec4(vec2(hitObjectGetShaderRecordBufferHandleEXT(h_0)), float(uint(hitObjectGetShaderBindingTableRecordIndexEXT(h_0))), float(uint(hitObjectGetRayFlagsEXT(h_0))));
    B_0.o_0[4] = near_0 * far_0;
}
