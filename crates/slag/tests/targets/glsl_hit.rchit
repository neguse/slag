// targets: spirv glsl
#version 460
#extension GL_EXT_ray_tracing : require
// What the shader receives can go on to the next one.
struct Path { vec3 color; float far; };
layout(location = 0) rayPayloadInEXT Path path;
layout(location = 1) rayPayloadEXT float light;
layout(binding = 0) uniform accelerationStructureEXT scene;
hitAttributeEXT vec2 place;

void main()
{
    vec3 normal = normalize(gl_ObjectToWorldEXT * vec4(place, 1, 0) + vec4(place, 0, 1) * gl_WorldToObject3x4EXT);
    vec3 from = gl_WorldRayOriginEXT + gl_WorldRayDirectionEXT * gl_HitTEXT;
    traceRayEXT(scene, 0, 0xFF, 0, 0, 0, from, gl_RayTminEXT, normal, gl_RayTmaxEXT, 1);
    traceRayEXT(scene, 0, 0xFF, 0, 0, 0, from, gl_RayTminEXT, normal, gl_RayTmaxEXT, 0);
    path.color *= vec3(gl_PrimitiveID, gl_InstanceCustomIndexEXT, gl_HitKindEXT) + gl_ObjectRayOriginEXT + light;
    path.far = float(gl_InstanceID + gl_GeometryIndexEXT + gl_IncomingRayFlagsEXT);
}
