#version 450

layout(location = 0)
out vec4 color_0;

void main()
{
    color_0 = vec4(float(int(uint(gl_Layer))), float(int(uint(gl_ViewportIndex))), 0.0, 1.0);
}
