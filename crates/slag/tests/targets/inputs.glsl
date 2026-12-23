#version 450
#extension GL_EXT_fragment_shader_barycentric : require

layout(location = 0) pervertexEXT in vec3 i_color_0[3];

layout(location = 1) pervertexEXT in vec2 i_corner_0[3];

layout(location = 0) out vec4 entryPointParam_vertices_0;

void main()
{
    vec3 c_0 = vec3(0.0);
    uint k_0 = 0U;
    for(;;)
    {
        if(!(k_0 < 3U))
        {
            break;
        }
        c_0 = c_0 + i_color_0[k_0] * gl_BaryCoordEXT[k_0];
        k_0 = k_0 + 1U;
    }
    entryPointParam_vertices_0 = vec4(c_0 + gl_BaryCoordNoPerspEXT, i_corner_0[2U].y);
}

#version 450

layout(location = 2) in vec3 i_normal_0;

layout(location = 4) in vec3 i_frame_1_0;

layout(location = 5) in vec3 i_turn_0_0;

layout(location = 6) in vec3 i_turn_1_0;

layout(location = 7) flat in int i_lod_0;

layout(location = 0) out vec4 entryPointParam_places_0;

void main()
{
    mat3x2 _S1 = transpose(mat2x3(interpolateAtCentroid(i_turn_0_0), interpolateAtCentroid(i_turn_1_0)));
    entryPointParam_places_0 = vec4(normalize(interpolateAtCentroid(i_normal_0)) + interpolateAtOffset(i_normal_0, vec2(0.1875, -0.25)) + interpolateAtSample(i_frame_1_0, int(uint(i_lod_0))) + _S1[2].xyx, interpolateAtCentroid(i_normal_0).y);
}
