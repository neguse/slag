#version 450
#extension GL_NV_compute_shader_derivatives : require

layout(local_size_x = 32, local_size_y = 1, local_size_z = 1) in;
layout(derivative_group_linearNV) in;
void main()
{
}
