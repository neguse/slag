#version 450
#extension GL_EXT_shader_explicit_arithmetic_types_float16 : require
#extension GL_EXT_shader_16bit_storage : require
#extension GL_EXT_shader_explicit_arithmetic_types_int16 : require

layout(std430, binding = 0) readonly buffer ByteAddressBuffer_0
{
    uint _data[];
} weights_0;

layout(std430, binding = 1) buffer ByteAddressBuffer_1
{
    uint _data[];
} gradients_0;

layout(std430, binding = 2) buffer StructuredBuffer_float_t_0
{
    float _data[];
} results_0;

struct List_0
{
    float16_t data_0[6];
};

layout(std430, binding = 0) readonly buffer ByteAddressBuffer_2
{
    float16_t _data[];
} weights_1;

struct List_1
{
    float data_1[6];
};

List_0 _productByLoops_0(float16_t input_0[8], int inputKind_0, int matrixOffset_0, int matrixKind_0, int k_0, int order_0, bool transposed_0, uint stride_0, bool never_0)
{
    List_0 result_0 = List_0(float16_t[6](0.0HF, 0.0HF, 0.0HF, 0.0HF, 0.0HF, 0.0HF));
    int j_0 = 0;
    for(;;)
    {
        if(never_0 || !(j_0 < 8))
        {
            break;
        }
        float16_t x_0 = input_0[j_0];
        int i_0 = 0;
        for(;;)
        {
            if(!(i_0 < 6))
            {
                break;
            }
            uint _S1 = uint(matrixOffset_0) + uint(i_0 * 16 + j_0 * 2);
            result_0.data_0[i_0] = result_0.data_0[i_0] + weights_1._data[_S1 / 2U] * x_0;
            i_0 = i_0 + 1;
        }
        j_0 = j_0 + 1;
    }
    return result_0;
}

List_0 _withBias_0(List_0 product_0, int biasOffset_0, int kind_0)
{
    List_0 result_1 = product_0;
    int i_1 = 0;
    for(;;)
    {
        if(!(i_1 < 6))
        {
            break;
        }
        result_1.data_0[i_1] = result_1.data_0[i_1] + float16_t(uintBitsToFloat(weights_0._data[(uint(biasOffset_0) + uint(i_1 * 4)) / 4U]));
        i_1 = i_1 + 1;
    }
    return result_1;
}

float _inputAt_0(uint input_1[2], int kind_1, int j_1)
{
    return float(int(((uint(int(input_1[j_1 / 4])) >> (uint(8 * (j_1 - 4 * (j_1 / 4))) & 31U)) & 255U) << 24U) >> 24);
}

uint _byteAt_0(int at_0)
{
    return (weights_0._data[uint(at_0 & -4) / 4U] >> (uint(8 * (at_0 & 3)) & 31U)) & 255U;
}

List_1 _productByLoops_1(uint input_2[2], int inputKind_1, int matrixOffset_1, int matrixKind_1, int k_1, int order_1, bool transposed_1, uint stride_1, bool never_1)
{
    List_1 result_2 = List_1(float[6](0.0, 0.0, 0.0, 0.0, 0.0, 0.0));
    int j_2 = 0;
    for(;;)
    {
        if(never_1 || !(j_2 < 7))
        {
            break;
        }
        float x_1 = _inputAt_0(input_2, 9, j_2);
        int i_2 = 0;
        for(;;)
        {
            if(!(i_2 < 6))
            {
                break;
            }
            result_2.data_1[i_2] = result_2.data_1[i_2] + float(int(_byteAt_0(int(uint(matrixOffset_1) + uint(j_2 * 8 + i_2))) << 24U) >> 24) * x_1;
            i_2 = i_2 + 1;
        }
        j_2 = j_2 + 1;
    }
    return result_2;
}

List_1 _productByLoops_2(List_0 input_3, int inputKind_2, int matrixOffset_2, int matrixKind_2, int k_2, int order_2, bool transposed_2, uint stride_2, bool never_2)
{
    List_1 result_3 = List_1(float[6](0.0, 0.0, 0.0, 0.0, 0.0, 0.0));
    int j_3 = 0;
    for(;;)
    {
        if(never_2 || !(j_3 < 6))
        {
            break;
        }
        float x_2 = float(input_3.data_0[j_3]);
        int i_3 = 0;
        for(;;)
        {
            if(!(i_3 < 6))
            {
                break;
            }
            result_3.data_1[i_3] = result_3.data_1[i_3] + uintBitsToFloat(gradients_0._data[(uint(matrixOffset_2) + uint(j_3 * 24 + i_3 * 4)) / 4U]) * x_2;
            i_3 = i_3 + 1;
        }
        j_3 = j_3 + 1;
    }
    return result_3;
}

void _addAt_0(int at_1, float16_t more_0, int bytes_0)
{
    int word_0 = at_1 & -4;
    int shift_0 = 8 * (at_1 & 3);
    uint old_0 = gradients_0._data[uint(word_0) / 4U];
    for(;;)
    {
        uint found_0 = atomicCompSwap(gradients_0._data[uint(word_0) / 4U], old_0, (old_0 & ~(65535U << (uint(shift_0) & 31U))) | ((uint(float16BitsToUint16(uint16BitsToFloat16(uint16_t((old_0 >> (uint(shift_0) & 31U)) & 65535U)) + more_0)) & 65535U) << (uint(shift_0) & 31U)));
        if(found_0 == old_0)
        {
            break;
        }
        old_0 = found_0;
    }
}

void _outerProductByLoops_0(int matrixOffset_3, List_0 a_0, float16_t b_0[8], int kind_2, int order_3, uint stride_3)
{
    int i_4 = 0;
    for(;;)
    {
        if(!(i_4 < 6))
        {
            break;
        }
        int j_4 = 0;
        for(;;)
        {
            if(!(j_4 < 8))
            {
                break;
            }
            _addAt_0(int(uint(matrixOffset_3) + uint(i_4 * 16 + j_4 * 2)), a_0.data_0[i_4] * b_0[j_4], 2);
            j_4 = j_4 + 1;
        }
        i_4 = i_4 + 1;
    }
}

void _outerProductByLoops_1(int matrixOffset_4, List_0 a_1, float16_t b_1[8], int kind_3, int order_4, uint stride_4)
{
    int i_5 = 0;
    for(;;)
    {
        if(!(i_5 < 6))
        {
            break;
        }
        int j_5 = 0;
        for(;;)
        {
            if(!(j_5 < 8))
            {
                break;
            }
            _addAt_0(int(uint(matrixOffset_4) + uint(i_5 * 16 + j_5 * 2)), a_1.data_0[i_5] * b_1[j_5], 2);
            j_5 = j_5 + 1;
        }
        i_5 = i_5 + 1;
    }
}

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint _S2 = gl_GlobalInvocationID.x;
    bool never_3 = ((_S2 * (_S2 + 1U)) & 1U) != 0U;
    float16_t input_4[8] = float16_t[8](weights_1._data[0U], weights_1._data[1U], weights_1._data[2U], weights_1._data[3U], weights_1._data[4U], weights_1._data[5U], weights_1._data[6U], weights_1._data[7U]);
    List_0 hidden_0 = _withBias_0(_productByLoops_0(input_4, 2, 128, 2, 8, 2, false, 0U, never_3), 1024, 3);
    List_1 packed_0 = _productByLoops_1(uint[2](weights_0._data[4U], weights_0._data[5U]), 9, 256, 5, 7, 0, true, 8U, never_3);
    List_1 own_0 = _productByLoops_2(hidden_0, 2, 0, 3, 6, 1, false, 24U, never_3);
    _outerProductByLoops_0(256, hidden_0, input_4, 2, 3, 0U);
    _outerProductByLoops_1(512, hidden_0, input_4, 2, 0, 16U);
    int i_6 = 0;
    for(;;)
    {
        if(!(i_6 < 6))
        {
            break;
        }
        _addAt_0(1024 + i_6 * 2, hidden_0.data_0[i_6], 2);
        i_6 = i_6 + 1;
    }
    float _S3 = packed_0.data_1[5U] + own_0.data_1[5U];
    List_1 sum_0 = List_1(float[6](packed_0.data_1[0U] + own_0.data_1[0U], packed_0.data_1[1U] + own_0.data_1[1U], packed_0.data_1[2U] + own_0.data_1[2U], packed_0.data_1[3U] + own_0.data_1[3U], packed_0.data_1[4U] + own_0.data_1[4U], _S3));
    results_0._data[gl_GlobalInvocationID.x] = sum_0.data_1[gl_GlobalInvocationID.x] + _S3;
}
