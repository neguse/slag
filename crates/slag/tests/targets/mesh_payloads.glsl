#version 450
#extension GL_EXT_mesh_shader : require
#extension GL_KHR_memory_scope_semantics : require

struct Visible_0
{
    uint count_0;
    uint ids_0[32];
    bool full_0;
};

shared Visible_0 visible_0;

taskPayloadSharedEXT Visible_0 visible_1;

void add_0(uint id_0)
{
    uint at_0 = atomicAdd(visible_0.count_0, 1U);
    visible_0.ids_0[at_0] = id_0;
}

layout(local_size_x = 32, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint id_1 = gl_GlobalInvocationID.x;
    if((id_1 & 1U) != 0U)
    {
        add_0(id_1);
    }
    visible_0.full_0 = false;
    controlBarrier(gl_ScopeWorkgroup, gl_ScopeWorkgroup, gl_StorageSemanticsShared, gl_SemanticsAcquireRelease);
    visible_1 = visible_0;
    EmitMeshTasksEXT(1U, 1U, 1U);
}

#version 450

struct Visible_0
{
    uint count_0;
    uint ids_0[32];
    bool full_0;
};

shared Visible_0 visible_0;

void add_0(uint id_0)
{
    uint at_0 = atomicAdd(visible_0.count_0, 1U);
    visible_0.ids_0[at_0] = id_0;
}

layout(local_size_x = 32, local_size_y = 1, local_size_z = 1) in;
void main()
{
    add_0(gl_GlobalInvocationID.x);
}

#version 450
#extension GL_EXT_mesh_shader : require

taskPayloadSharedEXT mat2x3 turns_0[2];

layout(local_size_x = 2, local_size_y = 1, local_size_z = 1) in;
void main()
{
    float _S1 = float(gl_LocalInvocationIndex);
    turns_0[gl_LocalInvocationIndex] = mat2x3(vec3(1.0, 2.0, 3.0) * _S1, vec3(4.0, 5.0, 6.0) * _S1);
    EmitMeshTasksEXT(1U, 1U, 1U);
}

#version 450
#extension GL_EXT_mesh_shader : require

out gl_MeshPerVertexEXT
{
    vec4 gl_Position;
} gl_MeshVerticesEXT[3];

layout(max_vertices = 3) out;
layout(max_primitives = 1) out;
layout(triangles) out;

taskPayloadSharedEXT mat2x3 from_0[2];

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    mat2x3 from_1[2] = from_0;
    SetMeshOutputsEXT(3U, 1U);
    uint k_0 = 0U;
    for(;;)
    {
        if(!(k_0 < 3U))
        {
            break;
        }
        mat2x3 _S1 = from_1[1];
        mat2x3 _S2 = from_1[0];
        gl_MeshVerticesEXT[k_0].gl_Position = vec4(_S1[0][k_0], _S2[1]);
        k_0 = k_0 + 1U;
    }
    gl_PrimitiveTriangleIndicesEXT[0U] = uvec3(0U, 1U, 2U);
}
