#version 450
#extension GL_ARB_shader_viewport_layer_array : require

layout(location = 0)
in vec4 place_0;

layout(location = 1)
in int layer_0;

invariant layout(location = 0)
out vec4 color_0;

void main()
{
    uint _S1 = uint(layer_0 > 3 ? 3 : layer_0);
    uint _S2 = uint(layer_0 & 1);
    color_0 = place_0;
    gl_Position = place_0;
    gl_Layer = int(_S1);
    gl_ViewportIndex = int(_S2);
}
