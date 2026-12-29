// targets: spirv glsl
#version 450
// A vertex shader can say where to draw.
layout(location = 0) in vec4 place;
layout(location = 1) in int layer;
layout(location = 0) invariant out vec4 color;

void main()
{
    gl_Position = place;
    gl_Layer = layer;
    gl_ViewportIndex = layer & 1;
    if (gl_Layer > 3)
        gl_Layer = 3;
    color = place;
}
