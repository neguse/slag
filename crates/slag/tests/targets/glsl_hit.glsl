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

layout(binding = 0)
uniform accelerationStructureEXT scene_0;

void main()
{
    vec3 normal_0 = normalize(gl_ObjectToWorldEXT * vec4(place_0, 1.0, 0.0) + vec4(place_0, 0.0, 1.0) * transpose(gl_WorldToObjectEXT));
    vec3 from_0 = gl_WorldRayOriginEXT + gl_WorldRayDirectionEXT * gl_RayTmaxEXT;
    traceRayEXT(scene_0, 0U, 255U, 0U, 0U, 0U, from_0, gl_RayTminEXT, normal_0, gl_RayTmaxEXT, 1);
    traceRayEXT(scene_0, 0U, 255U, 0U, 0U, 0U, from_0, gl_RayTminEXT, normal_0, gl_RayTmaxEXT, 0);
    path_0.color_0 = path_0.color_0 * (vec3(float(int(uint(gl_PrimitiveID))), float(int(uint(gl_InstanceCustomIndexEXT))), float(gl_HitKindEXT)) + gl_ObjectRayOriginEXT + light_0);
    path_0.far_0 = float(uint(int(uint(gl_InstanceID)) + int(uint(gl_GeometryIndexEXT))) + gl_IncomingRayFlagsEXT);
}
