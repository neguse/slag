#version 460
#extension GL_EXT_ray_query : require

layout(binding = 0)
uniform accelerationStructureEXT scene_0;

layout(std430, binding = 1) buffer StructuredBuffer_vec4_t_0
{
    vec4 _data[];
} results_0;

struct RayDesc_0
{
    vec3 Origin_0;
    float TMin_0;
    vec3 Direction_0;
    float TMax_0;
};

RayDesc_0 ray_to_0(vec3 place_0, float reach_0)
{
    return RayDesc_0(vec3(0.0), 0.0099999997764825821, normalize(place_0), reach_0);
}

layout(local_size_x = 8, local_size_y = 8, local_size_z = 1) in;
void main()
{
    rayQueryEXT query_0;
    RayDesc_0 ray_0 = ray_to_0(vec3(gl_GlobalInvocationID), 100.0);
    rayQueryInitializeEXT(query_0, scene_0, 16U, 255U, ray_0.Origin_0, ray_0.TMin_0, ray_0.Direction_0, ray_0.TMax_0);
    for(;;)
    {
        bool _S1 = rayQueryProceedEXT(query_0);
        if(!_S1)
        {
            break;
        }
        if(uint(rayQueryGetIntersectionTypeEXT(query_0, false)) == 0U)
        {
            if((rayQueryGetIntersectionTEXT(query_0, false) > 1.0) && (rayQueryGetIntersectionBarycentricsEXT(query_0, false).x < 0.5))
            {
                rayQueryConfirmIntersectionEXT(query_0);
            }
        }
        else
        {
            if(rayQueryGetIntersectionObjectRayDirectionEXT(query_0, false).y > 0.0)
            {
                rayQueryGenerateIntersectionEXT(query_0, length(rayQueryGetIntersectionObjectRayOriginEXT(query_0, false)));
            }
            else
            {
                if(uint(rayQueryGetIntersectionPrimitiveIndexEXT(query_0, false)) == 7U)
                {
                    rayQueryTerminateEXT(query_0);
                }
            }
        }
    }
    uint _S2 = gl_GlobalInvocationID.x;
    vec4 _S3;
    if(uint(rayQueryGetIntersectionTypeEXT(query_0, true)) == 1U)
    {
        float _S4 = float(uint(rayQueryGetRayFlagsEXT(query_0)));
        vec3 _S5 = vec4(rayQueryGetIntersectionTEXT(query_0, true), rayQueryGetIntersectionBarycentricsEXT(query_0, true), _S4).xyz + rayQueryGetIntersectionObjectToWorldEXT(query_0, true) * vec4(rayQueryGetIntersectionObjectRayOriginEXT(query_0, true), 1.0) + vec4(rayQueryGetWorldRayDirectionEXT(query_0), rayQueryGetRayTMinEXT(query_0)) * transpose(rayQueryGetIntersectionWorldToObjectEXT(query_0, true));
        float _S6 = _S4 + float(uint(rayQueryGetIntersectionInstanceIdEXT(query_0, true)) + uint(rayQueryGetIntersectionInstanceCustomIndexEXT(query_0, true)) * 2U) + float(uint(rayQueryGetIntersectionPrimitiveIndexEXT(query_0, true)) + uint(rayQueryGetIntersectionGeometryIndexEXT(query_0, true)) * 2U);
        vec4 text_0 = vec4(_S5, _S6);
        vec4 _S7;
        if(rayQueryGetIntersectionFrontFaceEXT(query_0, true))
        {
            _S7 = text_0;
        }
        else
        {
            _S7 = -text_0;
        }
        _S3 = _S7;
    }
    else
    {
        _S3 = vec4(0.0);
    }
    results_0._data[_S2] = _S3;
}

#version 460
#extension GL_EXT_ray_query : require

rayQueryEXT shared_0;

layout(binding = 0)
uniform accelerationStructureEXT scene_0;

layout(std430, binding = 1) buffer StructuredBuffer_vec4_t_0
{
    vec4 _data[];
} results_0;

struct RayDesc_0
{
    vec3 Origin_0;
    float TMin_0;
    vec3 Direction_0;
    float TMax_0;
};

RayDesc_0 ray_to_0(vec3 place_0, float reach_0)
{
    return RayDesc_0(vec3(0.0), 0.0099999997764825821, normalize(place_0), reach_0);
}

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    rayQueryEXT queries_0[3];
    int i_0 = 0;
    for(;;)
    {
        if(!(i_0 < 3))
        {
            break;
        }
        RayDesc_0 ray_0 = ray_to_0(vec3(gl_GlobalInvocationID + uint(i_0)), 10.0);
        rayQueryInitializeEXT(queries_0[i_0], scene_0, 1U, 255U, ray_0.Origin_0, ray_0.TMin_0, ray_0.Direction_0, ray_0.TMax_0);
        rayQueryProceedEXT(queries_0[i_0]);
        i_0 = i_0 + 1;
    }
    RayDesc_0 ray_1 = ray_to_0(vec3(gl_GlobalInvocationID), 10.0);
    rayQueryInitializeEXT(shared_0, scene_0, 0U, 255U, ray_1.Origin_0, ray_1.TMin_0, ray_1.Direction_0, ray_1.TMax_0);
    rayQueryProceedEXT(shared_0);
    uint _S1 = gl_GlobalInvocationID.x;
    uint _S2 = gl_GlobalInvocationID.x % 3U;
    float _S3 = float(uint(rayQueryGetRayFlagsEXT(queries_0[_S2])));
    vec3 _S4 = vec4(rayQueryGetIntersectionTEXT(queries_0[_S2], true), rayQueryGetIntersectionBarycentricsEXT(queries_0[_S2], true), _S3).xyz + rayQueryGetIntersectionObjectToWorldEXT(queries_0[_S2], true) * vec4(rayQueryGetIntersectionObjectRayOriginEXT(queries_0[_S2], true), 1.0);
    float _S5 = _S3 + float(uint(rayQueryGetIntersectionInstanceIdEXT(queries_0[_S2], true)) + uint(rayQueryGetIntersectionInstanceCustomIndexEXT(queries_0[_S2], true)) * 2U) + float(uint(rayQueryGetIntersectionPrimitiveIndexEXT(queries_0[_S2], true)) + uint(rayQueryGetIntersectionGeometryIndexEXT(queries_0[_S2], true)) * 2U);
    vec4 text_0 = vec4(_S4 + vec4(rayQueryGetWorldRayDirectionEXT(queries_0[_S2]), rayQueryGetRayTMinEXT(queries_0[_S2])) * transpose(rayQueryGetIntersectionWorldToObjectEXT(queries_0[_S2], true)), _S5);
    vec4 _S6;
    if(rayQueryGetIntersectionFrontFaceEXT(queries_0[_S2], true))
    {
        _S6 = text_0;
    }
    else
    {
        _S6 = -text_0;
    }
    float _S7 = float(uint(rayQueryGetRayFlagsEXT(shared_0)));
    vec3 _S8 = vec4(rayQueryGetIntersectionTEXT(shared_0, true), rayQueryGetIntersectionBarycentricsEXT(shared_0, true), _S7).xyz + rayQueryGetIntersectionObjectToWorldEXT(shared_0, true) * vec4(rayQueryGetIntersectionObjectRayOriginEXT(shared_0, true), 1.0);
    float _S9 = _S7 + float(uint(rayQueryGetIntersectionInstanceIdEXT(shared_0, true)) + uint(rayQueryGetIntersectionInstanceCustomIndexEXT(shared_0, true)) * 2U) + float(uint(rayQueryGetIntersectionPrimitiveIndexEXT(shared_0, true)) + uint(rayQueryGetIntersectionGeometryIndexEXT(shared_0, true)) * 2U);
    vec4 text_1 = vec4(_S8 + vec4(rayQueryGetWorldRayDirectionEXT(shared_0), rayQueryGetRayTMinEXT(shared_0)) * transpose(rayQueryGetIntersectionWorldToObjectEXT(shared_0, true)), _S9);
    vec4 _S10;
    if(rayQueryGetIntersectionFrontFaceEXT(shared_0, true))
    {
        _S10 = text_1;
    }
    else
    {
        _S10 = -text_1;
    }
    results_0._data[_S1] = _S6 + _S10;
}

#version 460
#extension GL_EXT_ray_query : require
#extension GL_EXT_ray_flags_primitive_culling : require
layout(primitive_culling);

layout(location = 0)
in vec3 place_0;

layout(location = 0)
out vec4 entryPointParam_shade_0;

struct Scene_0
{
    float reach_0;
};

layout(binding = 0, set = 1)
layout(std140) uniform block_Scene_0
{
    float reach_0;
} far_0;

layout(binding = 1, set = 1)
uniform accelerationStructureEXT far_geometry_0;

struct RayDesc_0
{
    vec3 Origin_0;
    float TMin_0;
    vec3 Direction_0;
    float TMax_0;
};

RayDesc_0 ray_to_0(vec3 place_1, float reach_1)
{
    return RayDesc_0(vec3(0.0), 0.0099999997764825821, normalize(place_1), reach_1);
}

bool is_hidden_0(vec3 place_2)
{
    rayQueryEXT search_0;
    RayDesc_0 ray_0 = ray_to_0(place_2, far_0.reach_0);
    rayQueryInitializeEXT(search_0, far_geometry_0, 516U, 15U, ray_0.Origin_0, ray_0.TMin_0, ray_0.Direction_0, ray_0.TMax_0);
    uint search_1 = 0U;
    for(;;)
    {
        bool _S1 = rayQueryProceedEXT(search_0);
        if(!_S1)
        {
            break;
        }
        search_1 = search_1 + 1U;
    }
    return (uint(rayQueryGetIntersectionTypeEXT(search_0, true)) != 0U) && (search_1 < 10U);
}

void main()
{
    bool _S2 = is_hidden_0(place_0);
    entryPointParam_shade_0 = vec4(_S2 ? 0.20000000298023224 : 1.0);
}
