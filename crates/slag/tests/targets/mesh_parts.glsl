#version 450
#extension GL_EXT_mesh_shader : require

out gl_MeshPerVertexEXT
{
    float gl_ClipDistance[3];
    vec4 gl_Position;
} gl_MeshVerticesEXT[3];

layout(max_vertices = 3) out;
layout(max_primitives = 1) out;
layout(triangles) out;

layout(location = 0) out vec2 corners_rows_0_0[3];

layout(location = 1) out vec2 corners_rows_1_0[3];

layout(location = 2) out vec2 corners_rows_2_0[3];

layout(location = 3) out vec3 corners_columns_0_0[3];

layout(location = 4) out vec3 corners_columns_1_0[3];

layout(local_size_x = 3, local_size_y = 1, local_size_z = 1) in;
void main()
{
    SetMeshOutputsEXT(3U, 1U);
    gl_MeshVerticesEXT[gl_LocalInvocationIndex].gl_Position = vec4(float(gl_LocalInvocationIndex));
    gl_MeshVerticesEXT[gl_LocalInvocationIndex].gl_ClipDistance[0] = 1.0;
    gl_MeshVerticesEXT[gl_LocalInvocationIndex].gl_ClipDistance[int(gl_LocalInvocationIndex & 1U) + 1] = 2.0;
    gl_MeshVerticesEXT[gl_LocalInvocationIndex].gl_ClipDistance[2] = 3.0;
    corners_rows_0_0[gl_LocalInvocationIndex] = vec2(3.0, 4.0);
    corners_rows_1_0[gl_LocalInvocationIndex].y = 5.0;
    corners_rows_2_0[gl_LocalInvocationIndex].yx = vec2(6.0, 7.0);
    corners_columns_0_0[gl_LocalInvocationIndex].x = 3.0;
    corners_columns_1_0[gl_LocalInvocationIndex].x = 4.0;
    corners_columns_1_0[gl_LocalInvocationIndex].y = 5.0;
    corners_columns_1_0[gl_LocalInvocationIndex].z = 6.0;
    corners_columns_0_0[gl_LocalInvocationIndex].z = 7.0;
    gl_PrimitiveTriangleIndicesEXT[0U] = uvec3(0U, 1U, 2U);
}
