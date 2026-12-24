#version 450
#extension GL_EXT_mesh_shader : require

struct Task_0
{
    uint ids_0[4];
    float size_0;
};

shared Task_0 task_0;

taskPayloadSharedEXT Task_0 task_1;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint i_0 = 0U;
    for(;;)
    {
        if(!(i_0 < 4U))
        {
            break;
        }
        task_0.ids_0[i_0] = gl_GlobalInvocationID.x + i_0;
        i_0 = i_0 + 1U;
    }
    task_0.size_0 = 1.0;
    task_1 = task_0;
    EmitMeshTasksEXT(4U, 1U, 1U);
}

#version 450
#extension GL_EXT_mesh_shader : require

out gl_MeshPerVertexEXT
{
    vec4 gl_Position;
} gl_MeshVerticesEXT[12];

perprimitiveEXT out gl_MeshPerPrimitiveEXT
{
    int gl_PrimitiveID;
    bool gl_CullPrimitiveEXT;
} gl_MeshPrimitivesEXT[4];

layout(max_vertices = 12) out;
layout(max_primitives = 4) out;
layout(triangles) out;

struct Task_0
{
    uint ids_0[4];
    float size_0;
};

taskPayloadSharedEXT Task_0 from_0;

layout(location = 0)
out vec3 corners_color_0[12];

perprimitiveEXT flat layout(location = 1)
out vec2 sides_shade_0[4];

struct GlobalParams_0
{
    vec4 view_0[4];
};

layout(binding = 0)
layout(std140) uniform block_GlobalParams_0
{
    vec4 view_0[4];
} globalParams_0;

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    Task_0 from_1 = from_0;
    SetMeshOutputsEXT(12U, 4U);
    uint k_0 = 0U;
    for(;;)
    {
        if(!(k_0 < 3U))
        {
            break;
        }
        vec3 c_0 = vec3(float(from_1.ids_0[gl_LocalInvocationIndex]));
        uint _S1 = gl_LocalInvocationIndex * 3U + k_0;
        gl_MeshVerticesEXT[_S1].gl_Position = vec4(float(gl_LocalInvocationIndex), float(k_0), from_1.size_0, 1.0) * mat4x4(globalParams_0.view_0[0U], globalParams_0.view_0[1U], globalParams_0.view_0[2U], globalParams_0.view_0[3U]);
        corners_color_0[_S1] = c_0;
        k_0 = k_0 + 1U;
    }
    gl_PrimitiveTriangleIndicesEXT[gl_LocalInvocationIndex] = uvec3(0U, 1U, 2U) + gl_LocalInvocationIndex * 3U;
    bool s_0 = from_1.ids_0[gl_LocalInvocationIndex] == 0U;
    vec2 s_1 = vec2(float(gl_WorkGroupID.x));
    gl_MeshPrimitivesEXT[gl_LocalInvocationIndex].gl_PrimitiveID = int(gl_LocalInvocationIndex);
    gl_MeshPrimitivesEXT[gl_LocalInvocationIndex].gl_CullPrimitiveEXT = s_0;
    sides_shade_0[gl_LocalInvocationIndex] = s_1;
}

#version 450
#extension GL_EXT_mesh_shader : require

out gl_MeshPerVertexEXT
{
    vec4 gl_Position;
} gl_MeshVerticesEXT[2];

layout(max_vertices = 2) out;
layout(max_primitives = 1) out;
layout(lines) out;

layout(location = 0)
out vec3 ends_color_0[2];

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    SetMeshOutputsEXT(2U, 1U);
    gl_MeshVerticesEXT[0U].gl_Position = vec4(0.0, 0.0, 0.0, 1.0);
    ends_color_0[0U] = vec3(1.0);
    gl_MeshVerticesEXT[1U].gl_Position = vec4(1.0, 0.0, 0.0, 1.0);
    ends_color_0[1U] = vec3(0.0);
    gl_PrimitiveLineIndicesEXT[0U] = uvec2(0U, 1U);
}
