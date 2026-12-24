#version 460
#extension GL_EXT_ray_query : require

struct Node_0
{
    uvec2 scene_0;
    uint mask_0;
};

layout(std430, binding = 1) readonly buffer StructuredBuffer_Node_t_0
{
    Node_0 _data[];
} nodes_0;

layout(std430, binding = 2) buffer StructuredBuffer_float_t_0
{
    float _data[];
} distances_0;

struct GlobalParams_0
{
    uvec2 world_0;
};

layout(binding = 0)
layout(std140) uniform block_GlobalParams_0
{
    uvec2 world_0;
} globalParams_0;

float nearest_0(uvec2 scene_1, uint mask_1)
{
    rayQueryEXT query_0;
    rayQueryInitializeEXT(query_0, accelerationStructureEXT(scene_1), 1U, mask_1, vec3(0.0), 0.0, vec3(0.0, 0.0, 1.0), 100.0);
    rayQueryProceedEXT(query_0);
    return rayQueryGetIntersectionTEXT(query_0, true);
}

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uvec2 bindless_0 = globalParams_0.world_0;
    uvec2 _S1;
    if(nodes_0._data[gl_GlobalInvocationID.x].mask_0 != 0U)
    {
        _S1 = nodes_0._data[gl_GlobalInvocationID.x].scene_0;
    }
    else
    {
        _S1 = bindless_0;
    }
    uint _S2 = gl_GlobalInvocationID.x;
    float _S3 = nearest_0(_S1, 255U);
    distances_0._data[_S2] = _S3;
}
