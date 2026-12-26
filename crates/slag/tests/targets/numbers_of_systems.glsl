#version 450
#extension GL_ARB_shader_draw_parameters : require

layout(location = 0)
out vec4 entryPointParam_vertex_color_0;

void main()
{
    float _S1 = float(uint(gl_InstanceIndex) - uint(gl_BaseInstanceARB));
    vec4 _S2 = vec4(_S1);
    gl_Position = vec4(float(uint(gl_VertexIndex) - uint(gl_BaseVertexARB)), _S1, 0.0, 1.0);
    entryPointParam_vertex_color_0 = _S2;
}

#version 450

layout(location = 0)
in vec4 v_color_0;

layout(location = 0)
out vec4 entryPointParam_fragment_0;

void main()
{
    entryPointParam_fragment_0 = gl_FrontFacing ? v_color_0 : gl_FragCoord;
}
