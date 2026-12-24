#version 460
#extension GL_EXT_ray_tracing : require
layout(binding = 0) uniform accelerationStructureEXT scene;
layout(location = 0) rayPayloadEXT vec4 near;

[shader("raygeneration")] void missing()
{
    traceRayEXT(scene, 0, 0xFF, 0, 0, 0, vec3(0), 0.1, vec3(1), 9.0, 3);
    executeCallableEXT(1, 0);
}
