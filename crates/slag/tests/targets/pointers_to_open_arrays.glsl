#version 450
#extension GL_EXT_buffer_reference : require
#extension GL_EXT_buffer_reference2 : require
#extension GL_EXT_scalar_block_layout : require

struct Vertex_0
{
    vec3 place_0;
    vec2 uv_0;
};

layout(buffer_reference, scalar, buffer_reference_align = 4) buffer BufferPointer_Mesh_0
{
    vec4 turn_0[4];
    uint count_0;
    Vertex_0 vertices_0[];
};

layout(buffer_reference, std430, buffer_reference_align = 4) buffer BufferPointer_vec3_0
{
    vec3 _data;
};

struct Scene_0
{
    BufferPointer_Mesh_0 mesh_0;
    BufferPointer_vec3_0 places_0;
};

layout(push_constant)
layout(std430) uniform block_Scene_0
{
    BufferPointer_Mesh_0 mesh_0;
    BufferPointer_vec3_0 places_0;
} scene_0;

layout(local_size_x = 64, local_size_y = 1, local_size_z = 1) in;
void main()
{
    if(!(gl_GlobalInvocationID.x >= scene_0.mesh_0.count_0))
    {
        BufferPointer_Mesh_0 _S1 = scene_0.mesh_0;
        (scene_0.places_0 + gl_GlobalInvocationID.x)._data = (vec4(scene_0.mesh_0.vertices_0[gl_GlobalInvocationID.x].place_0, 1.0) * mat4x4(_S1.turn_0[0U], _S1.turn_0[1U], _S1.turn_0[2U], _S1.turn_0[3U])).xyz + scene_0.mesh_0.vertices_0[0].uv_0.x;
        scene_0.mesh_0.vertices_0[gl_GlobalInvocationID.x].uv_0.y = 0.0;
    }
}
