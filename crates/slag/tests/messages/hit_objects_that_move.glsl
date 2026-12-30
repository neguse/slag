#version 460
// A ray through a scene that moves can be traced and sorted in one call only where rays start. The parts of that call can be used elsewhere too.
layout(location = 1) rayPayloadEXT float4 load;
RaytracingAccelerationStructure scene;
[shader("raygeneration")]
void start()
{
    hitObjectEXT h;
    hitObjectTraceMotionReorderExecuteEXT(h, scene, 0, 0xff, 0, 0, 0, float3(0), 0.0, float3(0, 0, 1), 10.0, 0.5, 1, 1, 1);
}
[shader("closesthit")]
void hit(inout float4 result)
{
    hitObjectEXT h;
    hitObjectTraceRayMotionEXT(h, scene, 0, 0xff, 0, 0, 0, float3(0), 0.0, float3(0, 0, 1), 10.0, 0.5, 1);
    hitObjectTraceMotionReorderExecuteEXT(h, scene, 0, 0xff, 0, 0, 0, float3(0), 0.0, float3(0, 0, 1), 10.0, 0.5, 1, 1, 1);
    result = load;
}
