#version 450

layout(vertices = 4) out;

layout(std430, binding = 0) readonly buffer StructuredBuffer_int_t_0
{
    int _data[];
} given_0;

void main()
{
    gl_out[gl_InvocationID].gl_Position = gl_in[gl_InvocationID].gl_Position;
    barrier();
    if(uint(gl_InvocationID) == 0U)
    {
        float _S1 = float(given_0._data[1]);
        gl_TessLevelOuter[0] = float(given_0._data[0]);
        gl_TessLevelOuter[1] = 2.0;
        gl_TessLevelOuter[2] = 3.0;
        gl_TessLevelOuter[3] = 4.0;
        gl_TessLevelInner[0] = 5.0;
        gl_TessLevelInner[1] = _S1;
    }
}

#version 450
#extension GL_EXT_shader_explicit_arithmetic_types_float16 : require
#extension GL_EXT_shader_16bit_storage : require

layout(vertices = 4) out;

layout(std430, binding = 0) readonly buffer StructuredBuffer_int_t_0
{
    int _data[];
} given_0;

void main()
{
    gl_out[gl_InvocationID].gl_Position = gl_in[gl_InvocationID].gl_Position;
    barrier();
    if(uint(gl_InvocationID) == 0U)
    {
        float _S1 = float(float16_t(given_0._data[1]));
        gl_TessLevelOuter[0] = float(double(given_0._data[0]));
        gl_TessLevelOuter[1] = 2.0;
        gl_TessLevelOuter[2] = 3.0;
        gl_TessLevelOuter[3] = 4.0;
        gl_TessLevelInner[0] = 5.0;
        gl_TessLevelInner[1] = _S1;
    }
}

#version 450

layout(vertices = 4) out;

layout(std430, binding = 0) readonly buffer StructuredBuffer_int_t_0
{
    int _data[];
} given_0;

void main()
{
    gl_out[gl_InvocationID].gl_Position = gl_in[gl_InvocationID].gl_Position;
    barrier();
    if(uint(gl_InvocationID) == 0U)
    {
        float _S1 = float(given_0._data[1]);
        gl_TessLevelOuter[0] = float(given_0._data[0]);
        gl_TessLevelOuter[1] = 2.0;
        gl_TessLevelOuter[2] = 3.0;
        gl_TessLevelOuter[3] = 4.0;
        gl_TessLevelInner[0] = 5.0;
        gl_TessLevelInner[1] = _S1;
    }
}
