#version 450

layout(location = 0)
in vec4 a_at_0;

layout(location = 1)
in float a_size_0;

layout(location = 2)
in vec4 b_at_0;

layout(location = 3)
in float b_size_0;

void main()
{
    gl_Position = a_at_0 * a_size_0 + b_at_0 * b_size_0;
}
