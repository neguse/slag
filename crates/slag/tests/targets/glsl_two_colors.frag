#version 450
// The second color is no other target: it says how the first one is mixed with what is there.
layout(location = 0) in vec4 tint;
layout(location = 0, index = 0) out vec4 color;
layout(location = 0, index = 1) out vec4 factor;

void main()
{
    color = tint;
    factor = vec4(tint.a);
}
