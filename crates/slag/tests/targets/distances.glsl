#version 450

layout(location = 0)
in vec4 at_0;

out float gl_ClipDistance[4];

out float gl_CullDistance[2];

void main()
{
    float v_0 = at_0.w;
    float _S1 = at_0.y;
    float _S2 = at_0.z;
    float v_1 = at_0.x;
    float v_2[2] = float[2](at_0.x + 1.0, at_0.y + 1.0);
    gl_Position = at_0;
    gl_ClipDistance[3] = v_0;
    gl_ClipDistance[1] = _S1;
    gl_ClipDistance[2] = _S2;
    gl_ClipDistance[0] = v_1;
    gl_CullDistance = v_2;
}

#version 450

in gl_PerVertex
{
    float gl_ClipDistance[4];
    float gl_CullDistance[2];
    vec4 gl_Position;
} gl_in[];

layout(triangles) in;
layout(max_vertices = 3) out;
layout(triangle_strip) out;

out float gl_ClipDistance[4];

out float gl_CullDistance[2];

struct List_0
{
    float data_0[2];
};

void main()
{
    int i_0 = 0;
    for(;;)
    {
        if(!(i_0 < 3))
        {
            break;
        }
        int _S1 = 2 - i_0;
        List_0 _S2 = List_0(float[2](gl_in[_S1].gl_ClipDistance[1], gl_in[_S1].gl_ClipDistance[2]));
        float one_0 = _S2.data_0[i_0 & 1];
        gl_Position = gl_in[i_0].gl_Position;
        gl_ClipDistance[3] = gl_in[i_0].gl_ClipDistance[3];
        gl_ClipDistance[1] = gl_in[i_0].gl_ClipDistance[1];
        gl_ClipDistance[2] = gl_in[i_0].gl_ClipDistance[2];
        gl_ClipDistance[0] = one_0;
        gl_CullDistance = gl_in[i_0].gl_CullDistance;
        EmitVertex();
        i_0 = i_0 + 1;
    }
}

#version 450
#extension GL_EXT_mesh_shader : require

out gl_MeshPerVertexEXT
{
    float gl_ClipDistance[4];
    float gl_CullDistance[2];
    vec4 gl_Position;
} gl_MeshVerticesEXT[3];

layout(max_vertices = 3) out;
layout(max_primitives = 1) out;
layout(triangles) out;

struct Clipped_0
{
    vec4 position_0;
    float last_0;
    float middle_0[2];
    float first_0;
    float hidden_0[2];
};

Clipped_0 clip_0(vec4 at_0)
{
    return Clipped_0(at_0, at_0.w, float[2](at_0.y, at_0.z), at_0.x, float[2](at_0.x + 1.0, at_0.y + 1.0));
}

layout(local_size_x = 3, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint i_0 = gl_LocalInvocationID.x;
    SetMeshOutputsEXT(3U, 1U);
    Clipped_0 _S1 = clip_0(vec4(float(i_0)));
    gl_MeshVerticesEXT[i_0].gl_Position = _S1.position_0;
    gl_MeshVerticesEXT[i_0].gl_ClipDistance[3] = _S1.last_0;
    float _S2 = _S1.middle_0[1U];
    gl_MeshVerticesEXT[i_0].gl_ClipDistance[1] = _S1.middle_0[0U];
    gl_MeshVerticesEXT[i_0].gl_ClipDistance[2] = _S2;
    gl_MeshVerticesEXT[i_0].gl_ClipDistance[0] = _S1.first_0;
    gl_MeshVerticesEXT[i_0].gl_CullDistance = _S1.hidden_0;
    gl_MeshVerticesEXT[i_0].gl_ClipDistance[2] = 2.0;
    gl_MeshVerticesEXT[i_0].gl_ClipDistance[0] = 3.0;
    gl_PrimitiveTriangleIndicesEXT[0U] = uvec3(0U, 1U, 2U);
}

#version 450

in float gl_ClipDistance[4];

in float gl_CullDistance[2];

layout(location = 0)
out vec4 entryPointParam_fade_0;

void main()
{
    entryPointParam_fade_0 = vec4(gl_ClipDistance[0], gl_ClipDistance[1], gl_ClipDistance[2], gl_ClipDistance[3]) * gl_CullDistance[1];
}
