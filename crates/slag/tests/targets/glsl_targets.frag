#version 450
// The location says the render target, whatever the order of the outputs.
layout(location = 2) out vec4 glow;
layout(location = 0) out vec4 color;
layout(location = 4) out vec2 motion[2];
layout(location = 0) in vec2 at;

void main()
{
    glow = vec4(at, 0.0, 1.0);
    color = vec4(1.0, at, 0.5);
    motion[0] = at;
    motion[1] = -at;
}
