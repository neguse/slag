#version 460
#extension GL_EXT_ray_tracing : require

struct Lamp_0
{
    vec3 at_0;
    float power_0;
};

layout(location = 0) callableDataEXT
Lamp_0 data_0;

struct Color_0
{
    vec4 value_0;
};

layout(location = 0) rayPayloadEXT
Color_0 payload_0;

layout(binding = 0)
uniform accelerationStructureEXT scene_0;

layout(std430, binding = 1) buffer StructuredBuffer_vec4_t_0
{
    vec4 _data[];
} image_0;

void main()
{
    uint at_1 = gl_LaunchIDEXT.x;
    vec3 _S1 = vec3(float(at_1), 0.0, -1.0);
    payload_0 = Color_0(vec4(0.0));
    traceRayEXT(scene_0, 1U, 255U, 0U, 0U, 0U, _S1, 0.0099999997764825821, vec3(0.0, 0.0, 1.0), 100.0, 0);
    Color_0 _S2 = payload_0;
    data_0 = Lamp_0(_S2.value_0.xyz, 1.0);
    executeCallableEXT(2U, 0);
    image_0._data[at_1] = _S2.value_0 * data_0.power_0;
}
