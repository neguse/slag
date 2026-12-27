#version 450

layout(location = 0)
in vec4 at_0;

out float gl_ClipDistance[5];

struct GlobalParams_0
{
    vec4 planes_0[5];
};

layout(binding = 0)
layout(std140) uniform block_GlobalParams_0
{
    vec4 planes_0[5];
} globalParams_0;

struct List_0
{
    float data_0[5];
};

void main()
{
    List_0 v_0;
    int i_0 = 0;
    for(;;)
    {
        if(!(i_0 < 5))
        {
            break;
        }
        v_0.data_0[i_0] = dot(at_0, globalParams_0.planes_0[uint(i_0)]);
        i_0 = i_0 + 1;
    }
    float _S1[5] = v_0.data_0;
    gl_Position = at_0;
    gl_ClipDistance = _S1;
}

#version 450
#extension GL_EXT_mesh_shader : require

out gl_MeshPerVertexEXT
{
    float gl_ClipDistance[5];
    vec4 gl_Position;
} gl_MeshVerticesEXT[3];

layout(max_vertices = 3) out;
layout(max_primitives = 1) out;
layout(triangles) out;

struct GlobalParams_0
{
    vec4 planes_0[5];
};

layout(binding = 0)
layout(std140) uniform block_GlobalParams_0
{
    vec4 planes_0[5];
} globalParams_0;

layout(local_size_x = 3, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint i_0 = gl_LocalInvocationID.x;
    SetMeshOutputsEXT(3U, 1U);
    gl_MeshVerticesEXT[i_0].gl_Position = globalParams_0.planes_0[i_0];
    int k_0 = 0;
    for(;;)
    {
        if(!(k_0 < 5))
        {
            break;
        }
        gl_MeshVerticesEXT[i_0].gl_ClipDistance[k_0] = dot(globalParams_0.planes_0[i_0], globalParams_0.planes_0[uint(k_0)]);
        k_0 = k_0 + 1;
    }
    gl_PrimitiveTriangleIndicesEXT[0U] = uvec3(0U, 1U, 2U);
}

#version 450

in float gl_ClipDistance[5];

flat layout(location = 0)
in uint which_0;

layout(location = 0)
out vec4 entryPointParam_colors_0;

void main()
{
    entryPointParam_colors_0 = vec4(gl_ClipDistance[which_0] * gl_ClipDistance[4]);
}
