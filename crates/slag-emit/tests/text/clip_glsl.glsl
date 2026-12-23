#version 450
#extension GL_ARB_shader_draw_parameters : require

out float gl_ClipDistance[6];

out float gl_CullDistance[2];

void main()
{
    float _S1 = float(uint(gl_VertexIndex - gl_BaseVertexARB));
    gl_Position = vec4(_S1);
    gl_ClipDistance[5] = _S1;
    gl_CullDistance = float[2](_S1, gl_ClipDistance[uint(gl_VertexIndex - gl_BaseVertexARB)]);
}
