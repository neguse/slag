#version 460
#extension GL_EXT_ray_tracing : require

struct Path_0
{
    vec3 color_0;
    float far_0;
};

layout(location = 0) rayPayloadInEXT
Path_0 path_0;

layout(location = 1) rayPayloadEXT
float light_0;

hitAttributeEXT
vec2 place_0;

layout(binding = 0) uniform accelerationStructureEXT scene_0;

mat4x3 get_0()
{
    return gl_ObjectToWorldEXT;
}

mat3x4 get_1()
{
    return transpose(gl_WorldToObjectEXT);
}

vec3 get_2()
{
    return gl_WorldRayOriginEXT;
}

vec3 get_3()
{
    return gl_WorldRayDirectionEXT;
}

float get_4()
{
    return gl_RayTmaxEXT;
}

float get_5()
{
    return gl_RayTminEXT;
}

float get_6()
{
    return gl_RayTmaxEXT;
}

int get_7()
{
    return int(uint(gl_PrimitiveID));
}

int get_8()
{
    return int(uint(gl_InstanceCustomIndexEXT));
}

uint get_9()
{
    return gl_HitKindEXT;
}

vec3 get_10()
{
    return gl_ObjectRayOriginEXT;
}

int get_11()
{
    return int(uint(gl_InstanceID));
}

int get_12()
{
    return int(uint(gl_GeometryIndexEXT));
}

uint get_13()
{
    return gl_IncomingRayFlagsEXT;
}

void main()
{
    vec3 normal_0 = normalize(get_0() * vec4(place_0, 1.0, 0.0) + vec4(place_0, 0.0, 1.0) * get_1());
    vec3 from_0 = get_2() + get_3() * get_4();
    traceRayEXT(scene_0, 0U, 255U, 0U, 0U, 0U, from_0, get_5(), normal_0, get_6(), 1);
    traceRayEXT(scene_0, 0U, 255U, 0U, 0U, 0U, from_0, get_5(), normal_0, get_6(), 0);
    path_0.color_0 = path_0.color_0 * (vec3(float(get_7()), float(get_8()), float(get_9())) + get_10() + light_0);
    path_0.far_0 = float(uint(get_11() + get_12()) + get_13());
}
