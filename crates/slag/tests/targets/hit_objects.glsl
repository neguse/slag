#version 460
#extension GL_EXT_ray_tracing : require
#extension GL_EXT_shader_invocation_reorder : require

struct Path_0
{
    vec4 color_0;
    uint depth_0;
};

layout(location = 0) rayPayloadEXT
Path_0 payload_0;

struct BuiltInTriangleIntersectionAttributes_0
{
    vec2 barycentrics_0;
};

layout(location = 0) hitObjectAttributeEXT
BuiltInTriangleIntersectionAttributes_0 attributes_0;

struct Ball_0
{
    vec3 normal_0;
};

layout(location = 1) hitObjectAttributeEXT
Ball_0 attributes_1;

layout(binding = 0)
uniform accelerationStructureEXT scene_0;

layout(rgba32f)
layout(binding = 1)
uniform writeonly image2D image_0;

struct RayDesc_0
{
    vec3 Origin_0;
    float TMin_0;
    vec3 Direction_0;
    float TMax_0;
};

RayDesc_0 rayTo_0(vec3 to_0)
{
    return RayDesc_0(vec3(0.0), 0.0099999997764825821, to_0, 100.0);
}

void main()
{
    uvec2 at_0 = gl_LaunchIDEXT.xy;
    RayDesc_0 Ray_0 = rayTo_0(vec3(vec2(at_0), 1.0));
    hitObjectEXT hit_0;
    payload_0 = Path_0(vec4(0.0), 0U);
    hitObjectTraceRayEXT(hit_0, scene_0, 0U, 255U, 0U, 1U, 0U, Ray_0.Origin_0, Ray_0.TMin_0, Ray_0.Direction_0, Ray_0.TMax_0, 0);
    Path_0 _S1 = payload_0;
    uint CoherenceHint_0;
    if(hitObjectIsHitEXT(hit_0))
    {
        CoherenceHint_0 = uint(hitObjectGetInstanceCustomIndexEXT(hit_0)) * 4U + uint(hitObjectGetGeometryIndexEXT(hit_0));
    }
    else
    {
        CoherenceHint_0 = 0U;
    }
    reorderThreadEXT(hit_0, CoherenceHint_0, 8U);
    payload_0 = _S1;
    hitObjectExecuteShaderEXT(hit_0, 0);
    Path_0 _S2 = payload_0;
    vec4 path_0;
    if(hitObjectIsHitEXT(hit_0) && (uint(hitObjectGetHitKindEXT(hit_0)) == 254U))
    {
        vec2 _S3 = _S2.color_0.xy;
        hitObjectGetAttributesEXT(hit_0, 0);
        vec4 path_1 = _S2.color_0;
        path_1.xy = _S3 + attributes_0.barycentrics_0;
        vec4 path_2 = path_1;
        path_2.xyz = path_1.xyz + mat4x3(vec3(1.0), vec3(1.0), vec3(1.0), vec3(1.0)) * vec4(hitObjectGetObjectRayOriginEXT(hit_0), 1.0);
        path_0 = path_2;
    }
    else
    {
        vec4 path_3;
        if(hitObjectIsHitEXT(hit_0))
        {
            hitObjectGetAttributesEXT(hit_0, 1);
            vec4 path_4 = _S2.color_0;
            path_4.xyz = attributes_1.normal_0;
            path_3 = path_4;
        }
        else
        {
            path_3 = _S2.color_0;
        }
        path_0 = path_3;
    }
    imageStore(image_0, ivec2(at_0), path_0);
}

#version 460
#extension GL_EXT_ray_tracing : require
#extension GL_EXT_shader_invocation_reorder : require

struct Shadow_0
{
    bool isLit_0;
};

layout(location = 1) rayPayloadEXT
Shadow_0 payload_0;

layout(rgba32f)
layout(binding = 1)
uniform writeonly image2D image_0;

struct RayDesc_0
{
    vec3 Origin_0;
    float TMin_0;
    vec3 Direction_0;
    float TMax_0;
};

RayDesc_0 rayTo_0(vec3 to_0)
{
    return RayDesc_0(vec3(0.0), 0.0099999997764825821, to_0, 100.0);
}

void main()
{
    uvec3 _S1 = gl_LaunchIDEXT;
    uvec2 at_0 = _S1.xy;
    hitObjectEXT hits_0[2];
    hitObjectRecordEmptyEXT(hits_0[0]);
    RayDesc_0 Ray_0 = rayTo_0(vec3(vec2(at_0), 2.0));
    hitObjectRecordMissEXT(hits_0[1], 1U, 2U, Ray_0.Origin_0, Ray_0.TMin_0, Ray_0.Direction_0, Ray_0.TMax_0);
    hitObjectSetShaderBindingTableRecordIndexEXT(hits_0[0], _S1.x);
    reorderThreadEXT(_S1.x, 4U);
    uint _S2 = _S1.x & 1U;
    if(hitObjectIsEmptyEXT(hits_0[_S2]))
    {
        reorderThreadEXT(hits_0[_S2]);
    }
    payload_0 = Shadow_0(false);
    hitObjectExecuteShaderEXT(hits_0[1], 1);
    float _S3;
    if(payload_0.isLit_0)
    {
        _S3 = hitObjectGetRayTMinEXT(hits_0[1]);
    }
    else
    {
        _S3 = float(uint(hitObjectGetShaderBindingTableRecordIndexEXT(hits_0[0])));
    }
    imageStore(image_0, ivec2(at_0), vec4(_S3));
}

#version 460
#extension GL_EXT_ray_tracing : require
#extension GL_EXT_shader_invocation_reorder : require

struct Path_0
{
    vec4 color_0;
    uint depth_0;
};

rayPayloadInEXT
Path_0 path_0;

layout(location = 0) rayPayloadEXT
Path_0 payload_0;

layout(binding = 0)
uniform accelerationStructureEXT scene_0;

struct RayDesc_0
{
    vec3 Origin_0;
    float TMin_0;
    vec3 Direction_0;
    float TMax_0;
};

RayDesc_0 rayTo_0(vec3 to_0)
{
    return RayDesc_0(vec3(0.0), 0.0099999997764825821, to_0, 100.0);
}

void main()
{
    uint _S1 = path_0.depth_0;
    path_0.depth_0 = _S1 + 1U;
    if(_S1 > 3U)
    {
        return;
    }
    RayDesc_0 Ray_0 = rayTo_0(gl_WorldRayDirectionEXT);
    hitObjectEXT hit_0;
    payload_0 = path_0;
    hitObjectTraceRayEXT(hit_0, scene_0, 0U, 255U, 0U, 1U, 0U, Ray_0.Origin_0, Ray_0.TMin_0, Ray_0.Direction_0, Ray_0.TMax_0, 0);
    path_0 = payload_0;
    if(!hitObjectIsMissEXT(hit_0))
    {
        payload_0 = path_0;
        hitObjectExecuteShaderEXT(hit_0, 0);
        path_0 = payload_0;
    }
}
