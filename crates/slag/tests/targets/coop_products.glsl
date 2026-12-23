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

layout(std430, binding = 2) buffer StructuredBuffer_float_0
{
    float _data[];
} results_0;

layout(std430, binding = 0) readonly buffer ByteAddressBuffer_2
{
    float16_t _data[];
} weights_1;

float16_t[8] load_0(int byteOffset16ByteAligned_0)
{
    uint _S1 = uint(byteOffset16ByteAligned_0);
    uint _S2 = _S1 + 2U;
    uint _S3 = _S1 + 4U;
    uint _S4 = _S1 + 6U;
    uint _S5 = _S1 + 8U;
    uint _S6 = _S1 + 10U;
    uint _S7 = _S1 + 12U;
    uint _S8 = _S1 + 14U;
    return float16_t[8](weights_1._data[_S1 / 2U], weights_1._data[_S2 / 2U], weights_1._data[_S3 / 2U], weights_1._data[_S4 / 2U], weights_1._data[_S5 / 2U], weights_1._data[_S6 / 2U], weights_1._data[_S7 / 2U], weights_1._data[_S8 / 2U]);
}

float16_t[6] x24init_0(int i_0)
{
    float16_t _S9 = float16_t(i_0);
    return float16_t[6](_S9, _S9, _S9, _S9, _S9, _S9);
}

float16_t _inputAt_0(float16_t input_0[8], int kind_0, int j_0)
{
    return input_0[j_0];
}

int _bytesOf_0(int kind_1)
{
    return 2;
}

int _strideOf_0(int order_0, uint stride_0, int numbers_0, int kind_2)
{
    return 8 * _bytesOf_0(2);
}

float16_t LoadByteOffset_0(int offset_0)
{
    uint _S10 = uint(offset_0);
    return weights_1._data[_S10 / 2U];
}

float16_t _numberAt_0(int at_0, int kind_3)
{
    return LoadByteOffset_0(at_0);
}

float16_t[6] _productByLoops_0(float16_t input_1[8], int inputKind_0, int matrixOffset_0, int matrixKind_0, int k_0, int order_1, bool transposed_0, uint stride_1)
{
    float16_t result_0[6] = x24init_0(0);
    int j_1 = 0;
    for(;;)
    {
        if(!(j_1 < 8))
        {
            break;
        }
        float16_t x_0 = _inputAt_0(input_1, 2, j_1);
        int i_1 = 0;
        for(;;)
        {
            if(!(i_1 < 6))
            {
                break;
            }
            result_0[i_1] = result_0[i_1] + _numberAt_0(matrixOffset_0 + (i_1 * _strideOf_0(2, 0U, 8, 2) + j_1 * _bytesOf_0(2)), 2) * x_0;
            i_1 = i_1 + 1;
        }
        j_1 = j_1 + 1;
    }
    return result_0;
}

int _bytesOf_1(int kind_4)
{
    return 4;
}

float LoadByteOffset_1(int offset_1)
{
    return uintBitsToFloat(weights_0._data[uint(offset_1) / 4U]);
}

float16_t _numberAt_1(int at_1, int kind_5)
{
    return float16_t(LoadByteOffset_1(at_1));
}

float16_t[6] _withBias_0(float16_t product_0[6], int biasOffset_0, int kind_6)
{
    float16_t result_1[6] = product_0;
    int i_2 = 0;
    for(;;)
    {
        if(!(i_2 < 6))
        {
            break;
        }
        result_1[i_2] = result_1[i_2] + _numberAt_1(biasOffset_0 + i_2 * _bytesOf_1(3), 3);
        i_2 = i_2 + 1;
    }
    return result_1;
}

uint[2] load_1(int byteOffset16ByteAligned_1)
{
    uint _S11 = uint(byteOffset16ByteAligned_1);
    return uint[2](weights_0._data[_S11 / 4U], weights_0._data[(_S11 + 4U) / 4U]);
}

float[6] x24init_1(int i_3)
{
    float _S12 = float(i_3);
    return float[6](_S12, _S12, _S12, _S12, _S12, _S12);
}

float _inputAt_1(uint input_2[2], int kind_7, int j_2)
{
    return float(int((uint(int(input_2[j_2 / 4])) >> (uint(8 * (j_2 - 4 * (j_2 / 4))) & 31U) & 255U) << 24U) >> 24);
}

int _strideOf_1(int order_2, uint stride_2, int numbers_1, int kind_8)
{
    return 8;
}

int _bytesOf_2(int kind_9)
{
    return 1;
}

uint LoadByteOffset_2(int offset_2)
{
    return weights_0._data[uint(offset_2) / 4U];
}

uint _byteAt_0(int at_2)
{
    return LoadByteOffset_2(at_2 & -4) >> (uint(8 * (at_2 & 3)) & 31U) & 255U;
}

float _numberAt_2(int at_3, int kind_10)
{
    return float(int(_byteAt_0(at_3) << 24U) >> 24);
}

float[6] _productByLoops_1(uint input_3[2], int inputKind_1, int matrixOffset_1, int matrixKind_1, int k_1, int order_3, bool transposed_1, uint stride_3)
{
    float result_2[6] = x24init_1(0);
    int j_3 = 0;
    for(;;)
    {
        if(!(j_3 < 7))
        {
            break;
        }
        float x_1 = _inputAt_1(input_3, 9, j_3);
        int i_4 = 0;
        for(;;)
        {
            if(!(i_4 < 6))
            {
                break;
            }
            result_2[i_4] = result_2[i_4] + _numberAt_2(matrixOffset_1 + (j_3 * _strideOf_1(0, 8U, 6, 5) + i_4 * _bytesOf_2(5)), 5) * x_1;
            i_4 = i_4 + 1;
        }
        j_3 = j_3 + 1;
    }
    return result_2;
}

float _inputAt_2(float16_t input_4[6], int kind_11, int j_4)
{
    return float(input_4[j_4]);
}

int _strideOf_2(int order_4, uint stride_4, int numbers_2, int kind_12)
{
    return 24;
}

float LoadByteOffset_3(int offset_3)
{
    return uintBitsToFloat(gradients_0._data[uint(offset_3) / 4U]);
}

float _numberAt_3(int at_4, int kind_13)
{
    return LoadByteOffset_3(at_4);
}

float[6] _productByLoops_2(float16_t input_5[6], int inputKind_2, int matrixOffset_2, int matrixKind_2, int k_2, int order_5, bool transposed_2, uint stride_5)
{
    float result_3[6] = x24init_1(0);
    int j_5 = 0;
    for(;;)
    {
        if(!(j_5 < 6))
        {
            break;
        }
        float x_2 = _inputAt_2(input_5, 2, j_5);
        int i_5 = 0;
        for(;;)
        {
            if(!(i_5 < 6))
            {
                break;
            }
            result_3[i_5] = result_3[i_5] + _numberAt_3(matrixOffset_2 + (j_5 * _strideOf_2(1, 24U, 6, 3) + i_5 * _bytesOf_1(3)), 3) * x_2;
            i_5 = i_5 + 1;
        }
        j_5 = j_5 + 1;
    }
    return result_3;
}

int _strideOf_3(int order_6, uint stride_6, int numbers_3, int kind_14)
{
    return 8 * _bytesOf_0(2);
}

uint _bitsOfSum_0(uint bits_0, float16_t more_0)
{
    return uint(float16BitsToUint16(uint16BitsToFloat16(uint16_t(bits_0)) + more_0));
}

void InterlockedCompareExchange_0(uint dest_0, uint compare_value_0, uint value_0, out uint original_value_0)
{
    uint _S13 = atomicCompSwap(gradients_0._data[dest_0 / 4U], compare_value_0, value_0);
    original_value_0 = _S13;
}

void _addAt_0(int at_5, float16_t more_1, int bytes_0)
{
    int word_0 = at_5 & -4;
    int shift_0 = 8 * (at_5 & 3);
    uint old_0 = gradients_0._data[uint(word_0) / 4U];
    for(;;)
    {
        uint found_0;
        InterlockedCompareExchange_0(uint(word_0), old_0, old_0 & ~(65535U << (uint(shift_0) & 31U)) | (_bitsOfSum_0(old_0 >> (uint(shift_0) & 31U) & 65535U, more_1) & 65535U) << (uint(shift_0) & 31U), found_0);
        if(found_0 == old_0)
        {
            break;
        }
        old_0 = found_0;
    }
}

void _addNumberAt_0(int at_6, int kind_15, float16_t more_2)
{
    _addAt_0(at_6, more_2, 2);
}

void _outerProductByLoops_0(int matrixOffset_3, float16_t a_0[6], float16_t b_0[8], int kind_16, int order_7, uint stride_7)
{
    int i_6 = 0;
    for(;;)
    {
        if(!(i_6 < 6))
        {
            break;
        }
        int j_6 = 0;
        for(;;)
        {
            if(!(j_6 < 8))
            {
                break;
            }
            _addNumberAt_0(matrixOffset_3 + (i_6 * _strideOf_3(3, 0U, 8, 2) + j_6 * _bytesOf_0(2)), 2, a_0[i_6] * b_0[j_6]);
            j_6 = j_6 + 1;
        }
        i_6 = i_6 + 1;
    }
}

int _strideOf_4(int order_8, uint stride_8, int numbers_4, int kind_17)
{
    return 16;
}

void _outerProductByLoops_1(int matrixOffset_4, float16_t a_1[6], float16_t b_1[8], int kind_18, int order_9, uint stride_9)
{
    int i_7 = 0;
    for(;;)
    {
        if(!(i_7 < 6))
        {
            break;
        }
        int j_7 = 0;
        for(;;)
        {
            if(!(j_7 < 8))
            {
                break;
            }
            _addNumberAt_0(matrixOffset_4 + (i_7 * _strideOf_4(0, 16U, 8, 2) + j_7 * _bytesOf_0(2)), 2, a_1[i_7] * b_1[j_7]);
            j_7 = j_7 + 1;
        }
        i_7 = i_7 + 1;
    }
}

float[6] x2B_0(float v0_0[6], float v1_0[6])
{
    return float[6](v0_0[0U] + v1_0[0U], v0_0[1U] + v1_0[1U], v0_0[2U] + v1_0[2U], v0_0[3U] + v1_0[3U], v0_0[4U] + v1_0[4U], v0_0[5U] + v1_0[5U]);
}

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    float16_t input_6[8] = load_0(0);
    float16_t hidden_0[6] = _withBias_0(_productByLoops_0(input_6, 2, 128, 2, 8, 2, false, 0U), 1024, 3);
    float packed_0[6] = _productByLoops_1(load_1(16), 9, 256, 5, 7, 0, true, 8U);
    float own_0[6] = _productByLoops_2(hidden_0, 2, 0, 3, 6, 1, false, 24U);
    _outerProductByLoops_0(256, hidden_0, input_6, 2, 3, 0U);
    _outerProductByLoops_1(512, hidden_0, input_6, 2, 0, 16U);
    int i_8 = 0;
    for(;;)
    {
        if(!(i_8 < 6))
        {
            break;
        }
        _addAt_0(1024 + i_8 * 2, hidden_0[i_8], 2);
        i_8 = i_8 + 1;
    }
    float sum_0[6] = x2B_0(packed_0, own_0);
    results_0._data[gl_GlobalInvocationID.x] = sum_0[gl_GlobalInvocationID.x] + sum_0[5];
}
