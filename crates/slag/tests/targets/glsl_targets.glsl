#version 450

layout(location = 0)
in vec2 at_0;

layout(location = 2)
out vec4 glow_0;

layout(location = 0)
out vec4 color_0;

layout(location = 4)
out vec2 motion_0[2];

void main()
{
    vec4 color_1 = vec4(1.0, at_0, 0.5);
    vec2 motion_1[2] = vec2[2](at_0, -at_0);
    glow_0 = vec4(at_0, 0.0, 1.0);
    color_0 = color_1;
    motion_0 = motion_1;
}
