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

struct List_0
{
    float data_0[8];
};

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

const int _S54[8] = int[8](3, 3, 3, 3, 3, 3, 3, 3);

List_0 activate_0(List_0 x_0)
{
    float _S1 = x_0.data_0[0U];
    float _S2 = x_0.data_0[1U];
    float _S3 = x_0.data_0[2U];
    float _S4 = x_0.data_0[3U];
    float _S5 = x_0.data_0[4U];
    float _S6 = x_0.data_0[5U];
    float _S7 = x_0.data_0[6U];
    float _S8 = x_0.data_0[7U];
    float _S9[8] = float[8](clamp(max(_S1, _S1 * 0.25), -1.0, 6.0), clamp(max(_S2, _S2 * 0.25), -1.0, 6.0), clamp(max(_S3, _S3 * 0.25), -1.0, 6.0), clamp(max(_S4, _S4 * 0.25), -1.0, 6.0), clamp(max(_S5, _S5 * 0.25), -1.0, 6.0), clamp(max(_S6, _S6 * 0.25), -1.0, 6.0), clamp(max(_S7, _S7 * 0.25), -1.0, 6.0), clamp(max(_S8, _S8 * 0.25), -1.0, 6.0));
    return List_0(_S9);
}

float16_t[6] CoopVec_x24init_0(Tuple_0 args_0)
{
    return float16_t[6](args_0.value0_0, args_0.value1_0, args_0.value2_0, args_0.value3_0, args_0.value4_0, args_0.value5_0);
}

void change_0(inout Layer_0 layer_0, uint at_0)
{
    layer_0.scale_0[at_0] = layer_0.scale_0[at_0] + 1.0;
    float16_t _S10[6] = layer_0.small_0;
    layer_0.small_0 = float16_t[6](_S10[0U] + 0.5HF, _S10[1U] + 0.5HF, _S10[2U] + 0.5HF, _S10[3U] + 0.5HF, _S10[4U] + 0.5HF, _S10[5U] + 0.5HF);
}

void CoopVec_store_0(List_0 this_0, int byteOffset16ByteAligned_0)
{
    int i_0 = 0;
    for(;;)
    {
        if(!(i_0 < 8))
        {
            break;
        }
        list_0._data[uint(byteOffset16ByteAligned_0) / 4U + uint(i_0)] = this_0.data_0[i_0];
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
        int _S11 = this_1[i_1];
        int _S12 = other_0[i_1];
        if(_S11 < _S12)
        {
            return true;
        }
        if(_S11 > _S12)
        {
            return false;
        }
        i_1 = i_1 + 1;
    }
    return same_0;
}

List_0 CoopVec_x24init_1(Tuple_1 args_1)
{
    return List_0(float[8](args_1.value0_1, args_1.value1_1, args_1.value2_1, args_1.value3_1, args_1.value4_1, args_1.value5_1, args_1.value6_0, args_1.value7_0));
}

layout(local_size_x = 8, local_size_y = 1, local_size_z = 1) in;
void main()
{
    float _S13 = uintBitsToFloat(weights_0._data[8U]);
    float _S14 = uintBitsToFloat(weights_0._data[9U]);
    float _S15 = uintBitsToFloat(weights_0._data[10U]);
    float _S16 = uintBitsToFloat(weights_0._data[11U]);
    float _S17 = uintBitsToFloat(weights_0._data[12U]);
    float _S18 = uintBitsToFloat(weights_0._data[13U]);
    float _S19 = uintBitsToFloat(weights_0._data[14U]);
    float _S20 = uintBitsToFloat(weights_0._data[15U]);
    Layer_0 layer_1;
    List_0 _S21 = activate_0(List_0(float[8](_S13, _S14, _S15, _S16, _S17, _S18, _S19, _S20)));
    float _S22[8] = float[8](_S21.data_0[0U] / 2.0 - _S13, _S21.data_0[1U] / 2.0 - _S14, _S21.data_0[2U] / 2.0 - _S15, _S21.data_0[3U] / 2.0 - _S16, _S21.data_0[4U] / 2.0 - _S17, _S21.data_0[5U] / 2.0 - _S18, _S21.data_0[6U] / 2.0 - _S19, _S21.data_0[7U] / 2.0 - _S20);
    layer_1.scale_0 = _S22;
    layer_1.small_0 = CoopVec_x24init_0(Tuple_0(1.0HF, 2.0HF, 3.0HF, 4.0HF, 5.0HF, float16_t(gl_GlobalInvocationID.x)));
    uint _S23 = gl_GlobalInvocationID.x & 7U;
    change_0(layer_1, _S23);
    float _S24[8] = layer_1.scale_0;
    bytes_0._data[16U] = floatBitsToUint(_S24[0U]);
    bytes_0._data[17U] = floatBitsToUint(_S24[1U]);
    bytes_0._data[18U] = floatBitsToUint(_S24[2U]);
    bytes_0._data[19U] = floatBitsToUint(_S24[3U]);
    bytes_0._data[20U] = floatBitsToUint(_S24[4U]);
    bytes_0._data[21U] = floatBitsToUint(_S24[5U]);
    bytes_0._data[22U] = floatBitsToUint(_S24[6U]);
    bytes_0._data[23U] = floatBitsToUint(_S24[7U]);
    float16_t _S25[6] = layer_1.small_0;
    float16_t _S26 = _S25[0U];
    bytes_1._data[64U] = _S26;
    float16_t _S27 = _S25[1U];
    bytes_1._data[65U] = _S27;
    float16_t _S28 = _S25[2U];
    bytes_1._data[66U] = _S28;
    float16_t _S29 = _S25[3U];
    bytes_1._data[67U] = _S29;
    float16_t _S30 = _S25[4U];
    bytes_1._data[68U] = _S30;
    float16_t _S31 = _S25[5U];
    bytes_1._data[69U] = _S31;
    float _S32 = -_S14;
    float _S33 = -_S15;
    float _S34 = -_S16;
    float _S35 = -_S17;
    float _S36 = -_S18;
    float _S37 = -_S19;
    float _S38 = -_S20;
    seen_0._data[0U] = floatBitsToUint(-_S13);
    seen_0._data[1U] = floatBitsToUint(_S32);
    seen_0._data[2U] = floatBitsToUint(_S33);
    seen_0._data[3U] = floatBitsToUint(_S34);
    seen_0._data[4U] = floatBitsToUint(_S35);
    seen_0._data[5U] = floatBitsToUint(_S36);
    seen_0._data[6U] = floatBitsToUint(_S37);
    seen_0._data[7U] = floatBitsToUint(_S38);
    CoopVec_store_0(List_0(float[8](exp(_S13), exp(_S14), exp(_S15), exp(_S16), exp(_S17), exp(_S18), exp(_S19), exp(_S20))), 16);
    int _S39 = int(_S13);
    int _S40 = int(_S14);
    int _S41 = int(_S15);
    int _S42 = int(_S16);
    int _S43 = int(_S17);
    int _S44 = int(_S18);
    int _S45 = int(_S19);
    int _S46 = int(_S20);
    int whole_0[8] = int[8](_S39, _S40, _S41, _S42, _S43, _S44, _S45, _S46);
    int _S47 = _S40 - 3 * (_S40 / 3);
    int _S48 = _S41 - 3 * (_S41 / 3);
    int _S49 = _S42 - 3 * (_S42 / 3);
    int _S50 = _S43 - 3 * (_S43 / 3);
    int _S51 = _S44 - 3 * (_S44 / 3);
    int _S52 = _S45 - 3 * (_S45 / 3);
    int _S53 = _S46 - 3 * (_S46 / 3);
    bytes_0._data[64U] = uint(_S39 - 3 * (_S39 / 3));
    bytes_0._data[65U] = uint(_S47);
    bytes_0._data[66U] = uint(_S48);
    bytes_0._data[67U] = uint(_S49);
    bytes_0._data[68U] = uint(_S50);
    bytes_0._data[69U] = uint(_S51);
    bytes_0._data[70U] = uint(_S52);
    bytes_0._data[71U] = uint(_S53);
    float _S55;
    if(CoopVec_before_0(whole_0, _S54, false))
    {
        _S55 = layer_1.scale_0[_S23];
    }
    else
    {
        _S55 = float(layer_1.small_0[2]);
    }
    list_0._data[0] = _S55;
    if(gl_GlobalInvocationID.x == 0U)
    {
        List_0 this_2 = List_0(float[8](tanh(_S13), tanh(_S14), tanh(_S15), tanh(_S16), tanh(_S17), tanh(_S18), tanh(_S19), tanh(_S20)));
        int i_2 = 0;
        for(;;)
        {
            if(!(i_2 < 8))
            {
                break;
            }
            shared_list_0[16U + uint(i_2)] = this_2.data_0[i_2];
            i_2 = i_2 + 1;
        }
    }
    controlBarrier(gl_ScopeWorkgroup, gl_ScopeWorkgroup, gl_StorageSemanticsShared, gl_SemanticsAcquireRelease);
    List_0 result_0 = List_0(float[8](0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0));
    int i_3 = 0;
    for(;;)
    {
        if(!(i_3 < 8))
        {
            break;
        }
        result_0.data_0[i_3] = shared_list_0[16U + uint(i_3)];
        i_3 = i_3 + 1;
    }
    list_0._data[1] = result_0.data_0[3];
    list_0._data[2] = CoopVec_x24init_1(Tuple_1(1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0)).data_0[_S23];
}
