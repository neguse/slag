#version 450
#extension GL_EXT_mesh_shader : require

out gl_MeshPerVertexEXT
{
    float gl_ClipDistance[3];
    vec4 gl_Position;
    float gl_PointSize;
} gl_MeshVerticesEXT[1];

layout(max_vertices = 1) out;
layout(max_primitives = 1) out;
layout(points) out;

layout(location = 0)
out vec3 vertices_color_0[1];

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    SetMeshOutputsEXT(1U, 1U);
    gl_MeshVerticesEXT[0U].gl_Position = vec4(1.0);
    gl_MeshVerticesEXT[0U].gl_PointSize = 2.0;
    gl_MeshVerticesEXT[0U].gl_ClipDistance[0] = 3.0;
    gl_MeshVerticesEXT[0U].gl_ClipDistance[1] = 4.0;
    gl_MeshVerticesEXT[0U].gl_ClipDistance[2] = 5.0;
    vertices_color_0[0U] = vec3(6.0);
    gl_PrimitivePointIndicesEXT[0U] = 0U;
}

#version 450
#extension GL_EXT_mesh_shader : require

out gl_MeshPerVertexEXT
{
    float gl_ClipDistance[3];
    vec4 gl_Position;
    float gl_PointSize;
} gl_MeshVerticesEXT[3];

layout(max_vertices = 3) out;
layout(max_primitives = 1) out;
layout(triangles) out;

layout(location = 0)
out vec3 vertices_color_0[3];

layout(local_size_x = 3, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint i_0 = gl_LocalInvocationID.x;
    SetMeshOutputsEXT(3U, 1U);
    float _S1 = float(i_0);
    float _S2 = float(2U * i_0);
    float _S3 = float(3U * i_0);
    vec3 _S4 = vec3(_S1);
    gl_MeshVerticesEXT[i_0].gl_Position = vec4(_S1);
    gl_MeshVerticesEXT[i_0].gl_PointSize = 1.0;
    gl_MeshVerticesEXT[i_0].gl_ClipDistance[0] = _S1;
    gl_MeshVerticesEXT[i_0].gl_ClipDistance[1] = _S2;
    gl_MeshVerticesEXT[i_0].gl_ClipDistance[2] = _S3;
    vertices_color_0[i_0] = _S4;
    gl_PrimitiveTriangleIndicesEXT[0U] = uvec3(0U, 1U, 2U);
}

#version 450

layout(location = 0)
in vec3 color_0;

layout(location = 0)
out vec4 entryPointParam_shade_0;

void main()
{
    entryPointParam_shade_0 = vec4(color_0, 1.0);
}
