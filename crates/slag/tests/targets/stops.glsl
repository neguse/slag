#version 450
#extension GL_EXT_shader_realtime_clock : require
#extension GL_ARB_gpu_shader_int64 : require
#extension GL_ARB_shader_clock : require
#extension GL_EXT_shader_explicit_arithmetic_types_int64 : require
#extension GL_EXT_shader_abort : require

layout(std430, binding = 0) buffer StructuredBuffer_uint_0
{
    uint _data[];
} result_0;

uint getRealtimeClockLow_0()
{
    uvec2 _S1 = clockRealtime2x32EXT();
    return _S1.x;
}

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uvec2 start_0 = clockRealtime2x32EXT();
    uint64_t own_0 = clockARB();
    if(gl_GlobalInvocationID.x > 4U)
    {
        abortEXT("too far: %u %d %f", gl_GlobalInvocationID.x, uint(gl_GlobalInvocationID.y > 2U), vec2(gl_GlobalInvocationID.yz));
    }
    uint _S2 = gl_GlobalInvocationID.x;
    uvec2 _S3 = clock2x32ARB();
    uint _S4 = _S3.x - uint(own_0);
    uint _S5 = getRealtimeClockLow_0();
    result_0._data[_S2] = _S4 + _S5 - start_0.x;
}
