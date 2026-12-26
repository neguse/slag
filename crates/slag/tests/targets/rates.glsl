#version 450
#extension GL_EXT_fragment_shading_rate : require

layout(location = 0)
in vec4 at_0;

void main()
{
    uint _S1 = uint(at_0.x);
    gl_Position = at_0;
    gl_PrimitiveShadingRateEXT = int(_S1);
}

#version 450
#extension GL_EXT_fragment_shading_rate : require

layout(points) in;
layout(max_vertices = 1) out;
layout(points) out;

layout(location = 0)
in vec4 from_0[1];

void main()
{
    gl_Position = from_0[0];
    gl_PrimitiveShadingRateEXT = int(1U);
    EmitVertex();
}

#version 450
#extension GL_EXT_mesh_shader : require
#extension GL_EXT_fragment_shading_rate : require

out gl_MeshPerVertexEXT
{
    vec4 gl_Position;
} gl_MeshVerticesEXT[3];

perprimitiveEXT out gl_MeshPerPrimitiveEXT
{
    int gl_PrimitiveShadingRateEXT;
} gl_MeshPrimitivesEXT[1];

layout(max_vertices = 3) out;
layout(max_primitives = 1) out;
layout(triangles) out;

layout(local_size_x = 3, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint i_0 = gl_LocalInvocationID.x;
    SetMeshOutputsEXT(3U, 1U);
    gl_MeshVerticesEXT[i_0].gl_Position = vec4(float(i_0));
    gl_PrimitiveTriangleIndicesEXT[0U] = uvec3(0U, 1U, 2U);
    gl_MeshPrimitivesEXT[0U].gl_PrimitiveShadingRateEXT = int(5U);
}

#version 450
#extension GL_EXT_fragment_shading_rate : require

layout(location = 0)
out vec4 entryPointParam_shade_0;

void main()
{
    entryPointParam_shade_0 = vec4(float(uint(gl_ShadingRateEXT)));
}
