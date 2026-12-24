#version 450
#extension GL_EXT_shader_explicit_arithmetic_types_float16 : require
#extension GL_EXT_shader_16bit_storage : require
#extension GL_KHR_memory_scope_semantics : require

shared float shared_list_0[64];

layout(std430, binding = 0) readonly buffer ByteAddressBuffer_0
{
    uint _data[];
} weights_0;

layout(std430, binding = 1) buffer ByteAddressBuffer_1
{
    uint _data[];
} bytes_0;

coherent layout(std430, binding = 2) buffer ByteAddressBuffer_2
{
    uint _data[];
} seen_0;

layout(std430, binding = 3) buffer StructuredBuffer_float_t_0
{
    float _data[];
} list_0;

struct Tuple_0
{
    float16_t value0_0;
    float16_t value1_0;
    float16_t value2_0;
    float16_t value3_0;
    float16_t value4_0;
    float16_t value5_0;
};

struct Layer_0
{
    float scale_0[8];
    float16_t small_0[6];
};

struct Tuple_1
{
    float value0_1;
    float value1_1;
    float value2_1;
    float value3_1;
    float value4_1;
    float value5_1;
    float value6_0;
    float value7_0;
};

layout(std430, binding = 1) buffer ByteAddressBuffer_3
{
    float16_t _data[];
} bytes_1;

const int _S38[8] = int[8](3, 3, 3, 3, 3, 3, 3, 3);

float[8] activate_0(float x_0[8])
{
    float _S1[8] = float[8](clamp(max(x_0[0U], x_0[0U] * 0.25), -1.0, 6.0), clamp(max(x_0[1U], x_0[1U] * 0.25), -1.0, 6.0), clamp(max(x_0[2U], x_0[2U] * 0.25), -1.0, 6.0), clamp(max(x_0[3U], x_0[3U] * 0.25), -1.0, 6.0), clamp(max(x_0[4U], x_0[4U] * 0.25), -1.0, 6.0), clamp(max(x_0[5U], x_0[5U] * 0.25), -1.0, 6.0), clamp(max(x_0[6U], x_0[6U] * 0.25), -1.0, 6.0), clamp(max(x_0[7U], x_0[7U] * 0.25), -1.0, 6.0));
    return _S1;
}

float16_t[6] CoopVec_x24init_0(Tuple_0 args_0)
{
    return float16_t[6](args_0.value0_0, args_0.value1_0, args_0.value2_0, args_0.value3_0, args_0.value4_0, args_0.value5_0);
}

void change_0(inout Layer_0 layer_0, uint at_0)
{
    layer_0.scale_0[at_0] = layer_0.scale_0[at_0] + 1.0;
    float16_t v0_0[6] = layer_0.small_0;
    layer_0.small_0 = float16_t[6](v0_0[0U] + 0.5HF, v0_0[1U] + 0.5HF, v0_0[2U] + 0.5HF, v0_0[3U] + 0.5HF, v0_0[4U] + 0.5HF, v0_0[5U] + 0.5HF);
}

void CoopVec_store_0(float this_0[8], int byteOffset16ByteAligned_0)
{
    int i_0 = 0;
    for(;;)
    {
        if(!(i_0 < 8))
        {
            break;
        }
        list_0._data[uint(byteOffset16ByteAligned_0) / 4U + uint(i_0)] = this_0[i_0];
        i_0 = i_0 + 1;
    }
}

bool CoopVec_before_0(int this_1[8], int other_0[8], bool same_0)
{
    int i_1 = 0;
    for(;;)
    {
        if(!(i_1 < 8))
        {
            break;
        }
        if(this_1[i_1] < other_0[i_1])
        {
            return true;
        }
        if(this_1[i_1] > other_0[i_1])
        {
            return false;
        }
        i_1 = i_1 + 1;
    }
    return same_0;
}

float[8] CoopVec_x24init_1(Tuple_1 args_1)
{
    return float[8](args_1.value0_1, args_1.value1_1, args_1.value2_1, args_1.value3_1, args_1.value4_1, args_1.value5_1, args_1.value6_0, args_1.value7_0);
}

layout(local_size_x = 8, local_size_y = 1, local_size_z = 1) in;
void main()
{
    float _S2 = uintBitsToFloat(weights_0._data[8U]);
    float _S3 = uintBitsToFloat(weights_0._data[9U]);
    float _S4 = uintBitsToFloat(weights_0._data[10U]);
    float _S5 = uintBitsToFloat(weights_0._data[11U]);
    float _S6 = uintBitsToFloat(weights_0._data[12U]);
    float _S7 = uintBitsToFloat(weights_0._data[13U]);
    float _S8 = uintBitsToFloat(weights_0._data[14U]);
    float _S9 = uintBitsToFloat(weights_0._data[15U]);
    Layer_0 layer_1;
    float v0_1[8] = activate_0(float[8](_S2, _S3, _S4, _S5, _S6, _S7, _S8, _S9));
    layer_1.scale_0 = float[8](v0_1[0U] / 2.0 - _S2, v0_1[1U] / 2.0 - _S3, v0_1[2U] / 2.0 - _S4, v0_1[3U] / 2.0 - _S5, v0_1[4U] / 2.0 - _S6, v0_1[5U] / 2.0 - _S7, v0_1[6U] / 2.0 - _S8, v0_1[7U] / 2.0 - _S9);
    layer_1.small_0 = CoopVec_x24init_0(Tuple_0(1.0HF, 2.0HF, 3.0HF, 4.0HF, 5.0HF, float16_t(gl_GlobalInvocationID.x)));
    change_0(layer_1, gl_GlobalInvocationID.x & 7U);
    float this_2[8] = layer_1.scale_0;
    bytes_0._data[16U] = floatBitsToUint(this_2[0U]);
    bytes_0._data[17U] = floatBitsToUint(this_2[1U]);
    bytes_0._data[18U] = floatBitsToUint(this_2[2U]);
    bytes_0._data[19U] = floatBitsToUint(this_2[3U]);
    bytes_0._data[20U] = floatBitsToUint(this_2[4U]);
    bytes_0._data[21U] = floatBitsToUint(this_2[5U]);
    bytes_0._data[22U] = floatBitsToUint(this_2[6U]);
    bytes_0._data[23U] = floatBitsToUint(this_2[7U]);
    float16_t this_3[6] = layer_1.small_0;
    float16_t _S10 = this_3[0U];
    bytes_1._data[64U] = _S10;
    float16_t _S11 = this_3[1U];
    bytes_1._data[65U] = _S11;
    float16_t _S12 = this_3[2U];
    bytes_1._data[66U] = _S12;
    float16_t _S13 = this_3[3U];
    bytes_1._data[67U] = _S13;
    float16_t _S14 = this_3[4U];
    bytes_1._data[68U] = _S14;
    float16_t _S15 = this_3[5U];
    bytes_1._data[69U] = _S15;
    float _S16 = -_S3;
    float _S17 = -_S4;
    float _S18 = -_S5;
    float _S19 = -_S6;
    float _S20 = -_S7;
    float _S21 = -_S8;
    float _S22 = -_S9;
    seen_0._data[0U] = floatBitsToUint(-_S2);
    seen_0._data[1U] = floatBitsToUint(_S16);
    seen_0._data[2U] = floatBitsToUint(_S17);
    seen_0._data[3U] = floatBitsToUint(_S18);
    seen_0._data[4U] = floatBitsToUint(_S19);
    seen_0._data[5U] = floatBitsToUint(_S20);
    seen_0._data[6U] = floatBitsToUint(_S21);
    seen_0._data[7U] = floatBitsToUint(_S22);
    CoopVec_store_0(float[8](exp(_S2), exp(_S3), exp(_S4), exp(_S5), exp(_S6), exp(_S7), exp(_S8), exp(_S9)), 16);
    int _S23 = int(_S2);
    int _S24 = int(_S3);
    int _S25 = int(_S4);
    int _S26 = int(_S5);
    int _S27 = int(_S6);
    int _S28 = int(_S7);
    int _S29 = int(_S8);
    int _S30 = int(_S9);
    int whole_0[8] = int[8](_S23, _S24, _S25, _S26, _S27, _S28, _S29, _S30);
    int _S31 = _S24 - 3 * (_S24 / 3);
    int _S32 = _S25 - 3 * (_S25 / 3);
    int _S33 = _S26 - 3 * (_S26 / 3);
    int _S34 = _S27 - 3 * (_S27 / 3);
    int _S35 = _S28 - 3 * (_S28 / 3);
    int _S36 = _S29 - 3 * (_S29 / 3);
    int _S37 = _S30 - 3 * (_S30 / 3);
    bytes_0._data[64U] = uint(_S23 - 3 * (_S23 / 3));
    bytes_0._data[65U] = uint(_S31);
    bytes_0._data[66U] = uint(_S32);
    bytes_0._data[67U] = uint(_S33);
    bytes_0._data[68U] = uint(_S34);
    bytes_0._data[69U] = uint(_S35);
    bytes_0._data[70U] = uint(_S36);
    bytes_0._data[71U] = uint(_S37);
    float _S39;
    if(CoopVec_before_0(whole_0, _S38, false))
    {
        _S39 = layer_1.scale_0[gl_GlobalInvocationID.x & 7U];
    }
    else
    {
        _S39 = float(layer_1.small_0[2]);
    }
    list_0._data[0] = _S39;
    if(gl_GlobalInvocationID.x == 0U)
    {
        float this_4[8] = float[8](tanh(_S2), tanh(_S3), tanh(_S4), tanh(_S5), tanh(_S6), tanh(_S7), tanh(_S8), tanh(_S9));
        int i_2 = 0;
        for(;;)
        {
            if(!(i_2 < 8))
            {
                break;
            }
            shared_list_0[16U + uint(i_2)] = this_4[i_2];
            i_2 = i_2 + 1;
        }
    }
    controlBarrier(gl_ScopeWorkgroup, gl_ScopeWorkgroup, gl_StorageSemanticsShared, gl_SemanticsAcquireRelease);
    float result_0[8] = float[8](0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    int i_3 = 0;
    for(;;)
    {
        if(!(i_3 < 8))
        {
            break;
        }
        result_0[i_3] = shared_list_0[16U + uint(i_3)];
        i_3 = i_3 + 1;
    }
    list_0._data[1] = result_0[3];
    float table_0[8] = CoopVec_x24init_1(Tuple_1(1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0));
    list_0._data[2] = table_0[gl_GlobalInvocationID.x & 7U];
}
