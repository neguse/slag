#version 450
#extension GL_EXT_mesh_shader : require

void sizes(uint n_0)
{
    SetMeshOutputsEXT(n_0 * 3U, n_0);
}
