#version 450

layout(vertices = 4) out;

struct GlobalParams_0
{
    vec4 wanted_0;
};

layout(binding = 0)
layout(std140) uniform block_GlobalParams_0
{
    vec4 wanted_0;
} globalParams_0;

void main()
{
    gl_out[gl_InvocationID].gl_Position = gl_in[gl_InvocationID].gl_Position;
    barrier();
    if(uint(gl_InvocationID) == 0U)
    {
        vec4 f_0 = globalParams_0.wanted_0;
        vec2 f_1 = globalParams_0.wanted_0.xw * gl_in[0].gl_Position.w;
        float _S1 = f_0.y;
        float _S2 = f_0.z;
        float _S3 = f_0.w;
        float _S4 = f_1.x;
        float _S5 = f_1.y;
        gl_TessLevelOuter[0] = f_0.x;
        gl_TessLevelOuter[1] = _S1;
        gl_TessLevelOuter[2] = _S2;
        gl_TessLevelOuter[3] = _S3;
        gl_TessLevelInner[0] = _S4;
        gl_TessLevelInner[1] = _S5;
    }
}
