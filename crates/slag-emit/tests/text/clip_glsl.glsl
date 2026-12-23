#version 450
#extension GL_ARB_shader_draw_parameters : require

out float gl_ClipDistance[6];

out float gl_CullDistance[2];

void main()
{
    float _S1 = float(uint(gl_VertexIndex - gl_BaseVertexARB));
    gl_Position = vec4(_S1);
    vec3 _S2 = vec3(_S1, 1.0, 2.0);
    vec3 _S3 = _S2 * _S2;
    gl_ClipDistance[0] = _S3[0];
    gl_ClipDistance[1] = _S3[1];
    gl_ClipDistance[2] = _S3[2];
    gl_ClipDistance[4] = _S2.yx.x;
    gl_ClipDistance[3] = _S2.yx.y;
    float _S4 = gl_ClipDistance[4];
    gl_ClipDistance[5] = _S4;
    gl_CullDistance = float[2](_S1, _S4);
    vec3 _S5 = vec3(gl_ClipDistance[0], gl_ClipDistance[1], gl_ClipDistance[2]) + _S2;
    gl_ClipDistance[0] = _S5[0];
    gl_ClipDistance[1] = _S5[1];
    gl_ClipDistance[2] = _S5[2];
}
