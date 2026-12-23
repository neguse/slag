#version 460
#extension GL_EXT_ray_tracing : require
layout(binding = 1) buffer Out { vec4 value; };
layout(location = 0) rayPayloadEXT vec4 near;
layout(location = 1) rayPayloadInEXT vec4 received;
layout(location = 2) rayPayloadInEXT vec4 other;

void take() { value = received; }
[shader("raygeneration")] void start() { take(); }
[shader("miss")] void sky() { take(); value += other; }
[shader("compute")] void plain() { near = vec4(1); value = near; }
