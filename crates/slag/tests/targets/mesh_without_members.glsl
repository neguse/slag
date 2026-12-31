#version 450
#extension GL_EXT_mesh_shader : require

out gl_MeshPerVertexEXT
{
    vec4 gl_Position;
} gl_MeshVerticesEXT[3];

layout(max_vertices = 3) out;
layout(max_primitives = 1) out;
layout(triangles) out;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    SetMeshOutputsEXT(3U, 1U);
    gl_PrimitiveTriangleIndicesEXT[0U] = uvec3(0U, 1U, 2U);
    int k_0 = 0;
    for(;;)
    {
        if(!(k_0 < 3))
        {
            break;
        }
        float _S1 = float(k_0);
        gl_MeshVerticesEXT[uint(k_0)].gl_Position = vec4(_S1, _S1, 0.0, 1.0);
        k_0 = k_0 + 1;
    }
}
