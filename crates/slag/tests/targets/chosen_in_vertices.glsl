#version 450
#extension GL_EXT_mesh_shader : require

out gl_MeshPerVertexEXT
{
    vec4 gl_Position;
} gl_MeshVerticesEXT[3];

layout(max_vertices = 3) out;
layout(max_primitives = 1) out;
layout(triangles) out;

layout(location = 0)
out vec3 vertices_blobs_0_0_at_0[3];

layout(location = 1)
out vec2 vertices_blobs_0_0_sizes_0[3][2];

layout(location = 3)
out vec3 vertices_blobs_0_1_at_0[3];

layout(location = 4)
out vec2 vertices_blobs_0_1_sizes_0[3][2];

layout(location = 6)
out vec3 vertices_blobs_1_0_at_0[3];

layout(location = 7)
out vec2 vertices_blobs_1_0_sizes_0[3][2];

layout(location = 9)
out vec3 vertices_blobs_1_1_at_0[3];

layout(location = 10)
out vec2 vertices_blobs_1_1_sizes_0[3][2];

perprimitiveEXT flat layout(location = 12)
out uvec2 primitives_marks_0[1][2];

perprimitiveEXT layout(location = 14)
out vec3 primitives_middle_0_at_0[1];

perprimitiveEXT layout(location = 15)
out vec2 primitives_middle_0_sizes_0[1][2];

perprimitiveEXT layout(location = 17)
out vec3 primitives_middle_1_at_0[1];

perprimitiveEXT layout(location = 18)
out vec2 primitives_middle_1_sizes_0[1][2];

struct GlobalParams_0
{
    int which_0;
};

layout(binding = 0)
layout(std140) uniform block_GlobalParams_0
{
    int which_0;
} globalParams_0;

const uvec2 _S7[2] = uvec2[2](uvec2(1U, 2U), uvec2(3U, 4U));

const vec2 _S8[2] = vec2[2](vec2(7.0), vec2(8.0));

const vec2 _S9[2] = vec2[2](vec2(70.0), vec2(80.0));

layout(local_size_x = 3, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint i_0 = gl_LocalInvocationID.x;
    SetMeshOutputsEXT(3U, 1U);
    gl_PrimitiveTriangleIndicesEXT[0U] = uvec3(0U, 1U, 2U);
    float _S1 = float(i_0);
    gl_MeshVerticesEXT[i_0].gl_Position = vec4(_S1, 0.0, 0.0, 1.0);
    vertices_blobs_0_0_at_0[i_0] = vec3(0.0);
    vertices_blobs_0_0_sizes_0[i_0] = vec2[2](vec2(0.0), vec2(0.0));
    vertices_blobs_0_1_at_0[i_0] = vec3(0.0);
    vertices_blobs_0_1_sizes_0[i_0] = vec2[2](vec2(0.0), vec2(0.0));
    vertices_blobs_1_0_at_0[i_0] = vec3(0.0);
    vertices_blobs_1_0_sizes_0[i_0] = vec2[2](vec2(0.0), vec2(0.0));
    vertices_blobs_1_1_at_0[i_0] = vec3(0.0);
    vertices_blobs_1_1_sizes_0[i_0] = vec2[2](vec2(0.0), vec2(0.0));
    uint _S2 = i_0 & 1U;
    int _S3 = globalParams_0.which_0;
    vec2 _S4 = vec2(10.0, _S1);
    switch(_S2)
    {
    case 0U:
        {
            switch(uint(_S3))
            {
            case 0U:
                {
                    vertices_blobs_0_0_at_0[i_0].yz = _S4;
                    break;
                }
            case 1U:
                {
                    vertices_blobs_0_1_at_0[i_0].yz = _S4;
                    break;
                }
            default:
                {
                    break;
                }
            }
            break;
        }
    case 1U:
        {
            switch(uint(_S3))
            {
            case 0U:
                {
                    vertices_blobs_1_0_at_0[i_0].yz = _S4;
                    break;
                }
            case 1U:
                {
                    vertices_blobs_1_1_at_0[i_0].yz = _S4;
                    break;
                }
            default:
                {
                    break;
                }
            }
            break;
        }
    default:
        {
            break;
        }
    }
    vec2 _S5 = vec2(20.0, _S1);
    switch(uint(globalParams_0.which_0))
    {
    case 0U:
        {
            vertices_blobs_0_1_sizes_0[i_0][_S2] = _S5;
            break;
        }
    case 1U:
        {
            vertices_blobs_1_1_sizes_0[i_0][_S2] = _S5;
            break;
        }
    default:
        {
            break;
        }
    }
    vec2 _S6[2] = vec2[2](vec2(33.0, 34.0), vec2(35.0, _S1));
    switch(uint(globalParams_0.which_0))
    {
    case 0U:
        {
            vertices_blobs_1_0_at_0[i_0] = vec3(30.0, 31.0, 32.0);
            vertices_blobs_1_0_sizes_0[i_0] = _S6;
            break;
        }
    case 1U:
        {
            vertices_blobs_1_1_at_0[i_0] = vec3(30.0, 31.0, 32.0);
            vertices_blobs_1_1_sizes_0[i_0] = _S6;
            break;
        }
    default:
        {
            break;
        }
    }
    if(i_0 == 0U)
    {
        primitives_marks_0[0U] = _S7;
        primitives_marks_0[0U][globalParams_0.which_0].y = 5U;
        primitives_middle_0_at_0[0U] = vec3(6.0);
        primitives_middle_0_sizes_0[0U] = _S8;
        primitives_middle_1_at_0[0U] = vec3(60.0);
        primitives_middle_1_sizes_0[0U] = _S9;
        switch(1U - uint(globalParams_0.which_0))
        {
        case 0U:
            {
                primitives_middle_0_sizes_0[0U][1] = vec2(9.0);
                break;
            }
        case 1U:
            {
                primitives_middle_1_sizes_0[0U][1] = vec2(9.0);
                break;
            }
        default:
            {
                break;
            }
        }
    }
}
