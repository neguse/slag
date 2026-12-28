#version 450
#extension GL_EXT_shader_explicit_arithmetic_types_int64 : require
#extension GL_EXT_shader_explicit_arithmetic_types_int16 : require
#extension GL_EXT_shader_16bit_storage : require

layout(std430, binding = 0) readonly buffer StructuredBuffer_int64_t_t_0
{
    int64_t _data[];
} wide_0;

layout(std430, binding = 1) readonly buffer StructuredBuffer_uint16_t_t_0
{
    uint16_t _data[];
} narrow_0;

layout(std430, binding = 2) readonly buffer StructuredBuffer_uint64_t_t_0
{
    uint64_t _data[];
} kinds_0;

layout(std430, binding = 3) buffer StructuredBuffer_int_t_0
{
    int _data[];
} result_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint i_0 = gl_GlobalInvocationID.x;
    int64_t _S1 = wide_0._data[i_0];
    int _S2 = -1;
    if(_S1 == 1L) _S2 = 0;
    if(_S1 == -7L) _S2 = 1;
    if(_S1 == 4294967296L) _S2 = 2;
    switch(_S2)
    {
    case 0:
    case 1:
        {
            result_0._data[0] = 1;
            break;
        }
    case 2:
        {
            result_0._data[0] = 2;
            break;
        }
    default:
        {
            result_0._data[0] = 3;
            break;
        }
    }
    uint16_t _S3 = narrow_0._data[i_0];
    int _S4 = -1;
    if(_S3 == uint16_t(65535)) _S4 = 0;
    if(_S3 == uint16_t(2)) _S4 = 1;
    switch(_S4)
    {
    case 0:
        {
            result_0._data[1] = 1;
            break;
        }
    case 1:
        {
            result_0._data[1] = 2;
            break;
        }
    default:
        {
            break;
        }
    }
    uint64_t _S5 = kinds_0._data[i_0];
    int _S6 = -1;
    if(_S5 == 1UL) _S6 = 0;
    if(_S5 == 21474836480UL) _S6 = 1;
    switch(_S6)
    {
    case 0:
        {
            result_0._data[2] = 1;
            break;
        }
    case 1:
        {
            result_0._data[2] = 2;
            break;
        }
    default:
        {
            break;
        }
    }
}
