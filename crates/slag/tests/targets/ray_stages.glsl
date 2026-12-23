#version 460
#extension GL_EXT_ray_tracing : require

struct Payload_0
{
    vec4 color_0;
    uint depth_0;
};

layout(location = 0) rayPayloadEXT
Payload_0 payload_0;

layout(binding = 0) uniform accelerationStructureEXT scene_0;

layout(rgba32f, binding = 1) uniform writeonly image2D image_0;

struct EntryPointParams_0
{
    vec3 eye_0;
};

layout(std430, shaderRecordEXT) buffer block_EntryPointParams_0
{
    vec3 eye_0;
} entryPointParams_0;

vec4 follow_0(vec3 from_0, vec3 to_0, uint depth_1)
{
    vec3 _S1 = normalize(to_0 - from_0);
    payload_0 = Payload_0(vec4(0.0), depth_1);
    traceRayEXT(scene_0, 16U, 255U, 0U, 1U, 0U, from_0, 0.0099999997764825821, _S1, 1000.0, 0);
    return payload_0.color_0;
}

void main()
{
    uvec2 at_0 = gl_LaunchIDEXT.xy;
    vec4 _S2 = follow_0(entryPointParams_0.eye_0, vec3(vec2(at_0) / vec2(gl_LaunchSizeEXT.xy), 1.0), 0U);
    imageStore(image_0, ivec2(at_0), _S2);
}

#version 460
#extension GL_EXT_ray_tracing : require

struct Payload_0
{
    vec4 color_0;
    uint depth_0;
};

rayPayloadInEXT
Payload_0 p_0;

void main()
{
    p_0.color_0 = vec4(gl_WorldRayDirectionEXT, gl_RayTminEXT);
}

#version 460
#extension GL_EXT_ray_tracing : require
#extension GL_EXT_control_flow_attributes : require

struct Payload_0
{
    vec4 color_0;
    uint depth_0;
};

rayPayloadInEXT
Payload_0 p_0;

layout(location = 0) rayPayloadEXT
Payload_0 payload_0;

struct Light_0
{
    vec3 at_0;
    vec3 color_1;
};

layout(location = 0) callableDataEXT
Light_0 data_0;

struct Hit_0
{
    vec3 normal_0;
};

hitAttributeEXT
Hit_0 hit_0;

layout(binding = 0) uniform accelerationStructureEXT scene_0;

mat3x3 _cut_0(mat3x4 value_0)
{
    mat3x3 result_0;
    int r_0 = 0;
    [[unroll]]
    for(;;)
    {
        if(!(r_0 < 3))
        {
            break;
        }
        int c_0 = 0;
        [[unroll]]
        for(;;)
        {
            if(!(c_0 < 3))
            {
                break;
            }
            result_0[r_0][c_0] = value_0[r_0][c_0];
            c_0 = c_0 + 1;
        }
        r_0 = r_0 + 1;
    }
    return result_0;
}

mat3x3 x24init_0(mat3x4 value_1)
{
    return _cut_0(value_1);
}

vec4 follow_0(vec3 from_0, vec3 to_0, uint depth_1)
{
    vec3 _S1 = normalize(to_0 - from_0);
    payload_0 = Payload_0(vec4(0.0), depth_1);
    traceRayEXT(scene_0, 16U, 255U, 0U, 1U, 0U, from_0, 0.0099999997764825821, _S1, 1000.0, 0);
    return payload_0.color_0;
}

void main()
{
    vec3 at_1 = gl_WorldRayOriginEXT + gl_WorldRayDirectionEXT * gl_RayTmaxEXT;
    vec3 normal_1 = hit_0.normal_0 * x24init_0(transpose(gl_ObjectToWorldEXT));
    uint _S2 = uint(gl_InstanceCustomIndexEXT);
    data_0 = Light_0(at_1, vec3(0.0));
    executeCallableEXT(_S2, 0);
    Light_0 _S3 = data_0;
    p_0.color_0.xyz = _S3.color_1 * dot(normal_1, normalize(_S3.at_0 - at_1));
    if(p_0.depth_0 < 3U)
    {
        vec4 _S4 = p_0.color_0;
        vec4 _S5 = follow_0(at_1, reflect(gl_WorldRayDirectionEXT, normal_1), p_0.depth_0 + 1U);
        p_0.color_0 = _S4 + _S5;
    }
}

#version 460
#extension GL_EXT_ray_tracing : require

struct Payload_0
{
    vec4 color_0;
    uint depth_0;
};

rayPayloadInEXT
Payload_0 p_0;

struct BuiltInTriangleIntersectionAttributes_0
{
    vec2 barycentrics_0;
};

hitAttributeEXT
BuiltInTriangleIntersectionAttributes_0 at_0;

void main()
{
    BuiltInTriangleIntersectionAttributes_0 at_1 = at_0;
    p_0.depth_0 = p_0.depth_0 + 1U;
    if(at_1.barycentrics_0.x < 0.10000000149011612)
    {
        ignoreIntersectionEXT;
    }
    if(gl_HitKindEXT == 255U || (gl_IncomingRayFlagsEXT & 1U) != 0U)
    {
        terminateRayEXT;
    }
    p_0.color_0.w = float(uint(gl_InstanceID) + uint(gl_GeometryIndexEXT));
}

#version 460
#extension GL_EXT_ray_tracing : require

struct Hit_0
{
    vec3 normal_0;
};

hitAttributeEXT
Hit_0 attributes_0;

struct Sphere_0
{
    vec3 center_0;
    float radius_0;
};

layout(std430, binding = 2) readonly buffer StructuredBuffer_Sphere_0
{
    Sphere_0 _data[];
} spheres_0;

struct Sphere_1
{
    vec3 center_1;
    float radius_1;
};

layout(std140, shaderRecordEXT) buffer block_Sphere_0
{
    vec3 center_1;
    float radius_1;
} record_0;

void main()
{
    uint _S1 = uint(gl_PrimitiveID);
    vec3 away_0 = gl_ObjectRayOriginEXT - spheres_0._data[_S1].center_0;
    float b_0 = dot(away_0, gl_ObjectRayDirectionEXT);
    float root_0 = b_0 * b_0 - dot(away_0, away_0) + spheres_0._data[_S1].radius_0 * record_0.radius_1;
    if(root_0 < 0.0)
    {
        return;
    }
    float near_0 = -b_0 - sqrt(root_0);
    attributes_0 = Hit_0(away_0 + near_0 * gl_ObjectRayDirectionEXT);
    bool _S2 = reportIntersectionEXT(near_0, 1U);
    if(!_S2)
    {
        float _S3 = near_0 + 2.0 * sqrt(root_0);
        attributes_0 = Hit_0(-away_0 * gl_RayTmaxEXT);
        reportIntersectionEXT(_S3, 2U);
    }
}

#version 460
#extension GL_EXT_ray_tracing : require

struct Light_0
{
    vec3 at_0;
    vec3 color_0;
};

callableDataInEXT
Light_0 light_0;

struct Sphere_0
{
    vec3 center_0;
    float radius_0;
};

layout(std140, shaderRecordEXT) buffer block_Sphere_0
{
    vec3 center_0;
    float radius_0;
} record_0;

void main()
{
    light_0.color_0 = record_0.center_0 / dot(light_0.at_0, light_0.at_0);
}
