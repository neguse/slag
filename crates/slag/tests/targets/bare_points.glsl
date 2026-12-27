#version 450

layout(vertices = 4) out;

layout(location = 0)
in vec4 from_0[];

layout(location = 0)
out vec3 entryPointParam_points_0[4];

struct List_0
{
    float data_0[4];
};

void main()
{
    entryPointParam_points_0[gl_InvocationID] = from_0[gl_InvocationID].xyz;
    barrier();
    if(uint(gl_InvocationID) == 0U)
    {
        List_0 f_0;
        int i_0 = 0;
        for(;;)
        {
            if(!(i_0 < 4))
            {
                break;
            }
            f_0.data_0[i_0] = from_0[i_0].w;
            i_0 = i_0 + 1;
        }
        float f_1 = entryPointParam_points_0[0].x;
        float f_2 = entryPointParam_points_0[3].y;
        float _S1[4] = f_0.data_0;
        gl_TessLevelOuter[0] = _S1[0];
        gl_TessLevelOuter[1] = _S1[1];
        gl_TessLevelOuter[2] = _S1[2];
        gl_TessLevelOuter[3] = _S1[3];
        gl_TessLevelInner[0] = f_1;
        gl_TessLevelInner[1] = f_2;
    }
}

#version 450

layout(quads, equal_spacing) in;

patch layout(location = 1)
in vec2 shift_0[2];

layout(location = 0)
in vec3 made_0[];

void main()
{
    gl_Position = vec4(mix(mix(made_0[0], made_0[1], vec3(gl_TessCoord.x)), mix(made_0[2], made_0[3], vec3(gl_TessCoord.x)), vec3(gl_TessCoord.y)), gl_TessLevelOuter[1]) + shift_0[1].xyxy;
}

#version 450

layout(triangles) in;
layout(max_vertices = 1) out;
layout(points) out;

layout(location = 0)
in vec4 from_0[3];

void main()
{
    gl_Position = from_0[1];
    EmitVertex();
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

perprimitiveEXT flat layout(location = 0)
out uint number_0[1];

layout(local_size_x = 3, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint i_0 = gl_GlobalInvocationID.x;
    SetMeshOutputsEXT(3U, 1U);
    gl_MeshVerticesEXT[i_0].gl_Position = vec4(float(i_0), 0.0, 0.0, 1.0);
    if(i_0 == 0U)
    {
        gl_PrimitiveTriangleIndicesEXT[0U] = uvec3(0U, 1U, 2U);
        number_0[0U] = 7U;
    }
}
