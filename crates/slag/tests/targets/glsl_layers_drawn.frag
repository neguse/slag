// targets: spirv glsl hlsl
#version 450
// The same variables tell a fragment shader where it draws.
layout(location = 0) out vec4 color;

void main() { color = vec4(gl_Layer, gl_ViewportIndex, 0.0, 1.0); }
