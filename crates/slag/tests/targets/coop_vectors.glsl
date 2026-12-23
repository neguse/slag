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

layout(std430, binding = 2) coherent buffer ByteAddressBuffer_2
{
    uint _data[];
} seen_0;

layout(std430, binding = 3) buffer StructuredBuffer_float_0
{
    float _data[];
} list_0;

struct Tuplex3Chalfx2Cx20halfx2Cx20halfx2Cx20halfx2Cx20halfx2Cx20halfx3E_0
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

const float16_t _S5[6] = float16_t[6](0.5HF, 0.5HF, 0.5HF, 0.5HF, 0.5HF, 0.5HF);

layout(std430, binding = 1) buffer ByteAddressBuffer_3
{
    float16_t _data[];
} bytes_1;

struct Tuplex3Cfloatx2Cx20floatx2Cx20floatx2Cx20floatx2Cx20floatx2Cx20floatx2Cx20floatx2Cx20floatx3E_0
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

const float _S37[8] = float[8](2.0, 2.0, 2.0, 2.0, 2.0, 2.0, 2.0, 2.0);

const int _S38[8] = int[8](3, 3, 3, 3, 3, 3, 3, 3);

float[8] load_0(int byteOffset16ByteAligned_0)
{
    uint _S1 = uint(byteOffset16ByteAligned_0);
    float _S2[8] = float[8](uintBitsToFloat(weights_0._data[_S1 / 4U]), uintBitsToFloat(weights_0._data[(_S1 + 4U) / 4U]), uintBitsToFloat(weights_0._data[(_S1 + 8U) / 4U]), uintBitsToFloat(weights_0._data[(_S1 + 12U) / 4U]), uintBitsToFloat(weights_0._data[(_S1 + 16U) / 4U]), uintBitsToFloat(weights_0._data[(_S1 + 20U) / 4U]), uintBitsToFloat(weights_0._data[(_S1 + 24U) / 4U]), uintBitsToFloat(weights_0._data[(_S1 + 28U) / 4U]));
    return _S2;
}

float[8] x2A_0(float lhs_0[8], float rhs_0)
{
    return float[8](lhs_0[0U] * rhs_0, lhs_0[1U] * rhs_0, lhs_0[2U] * rhs_0, lhs_0[3U] * rhs_0, lhs_0[4U] * rhs_0, lhs_0[5U] * rhs_0, lhs_0[6U] * rhs_0, lhs_0[7U] * rhs_0);
}

float[8] activate_0(float x_0[8])
{
    float _S3[8] = x2A_0(x_0, 0.25);
    float _S4[8] = float[8](clamp(max(x_0[0U], _S3[0U]), -1.0, 6.0), clamp(max(x_0[1U], _S3[1U]), -1.0, 6.0), clamp(max(x_0[2U], _S3[2U]), -1.0, 6.0), clamp(max(x_0[3U], _S3[3U]), -1.0, 6.0), clamp(max(x_0[4U], _S3[4U]), -1.0, 6.0), clamp(max(x_0[5U], _S3[5U]), -1.0, 6.0), clamp(max(x_0[6U], _S3[6U]), -1.0, 6.0), clamp(max(x_0[7U], _S3[7U]), -1.0, 6.0));
    return _S4;
}

float[8] x2F_0(float v0_0[8], float v1_0[8])
{
    return float[8](v0_0[0U] / v1_0[0U], v0_0[1U] / v1_0[1U], v0_0[2U] / v1_0[2U], v0_0[3U] / v1_0[3U], v0_0[4U] / v1_0[4U], v0_0[5U] / v1_0[5U], v0_0[6U] / v1_0[6U], v0_0[7U] / v1_0[7U]);
}

float[8] x2D_0(float v0_1[8], float v1_1[8])
{
    return float[8](v0_1[0U] - v1_1[0U], v0_1[1U] - v1_1[1U], v0_1[2U] - v1_1[2U], v0_1[3U] - v1_1[3U], v0_1[4U] - v1_1[4U], v0_1[5U] - v1_1[5U], v0_1[6U] - v1_1[6U], v0_1[7U] - v1_1[7U]);
}

float16_t[6] x24init_0(Tuplex3Chalfx2Cx20halfx2Cx20halfx2Cx20halfx2Cx20halfx2Cx20halfx3E_0 args_0)
{
    return float16_t[6](args_0.value0_0, args_0.value1_0, args_0.value2_0, args_0.value3_0, args_0.value4_0, args_0.value5_0);
}

float16_t[6] x2B_0(float16_t v0_2[6], float16_t v1_2[6])
{
    return float16_t[6](v0_2[0U] + v1_2[0U], v0_2[1U] + v1_2[1U], v0_2[2U] + v1_2[2U], v0_2[3U] + v1_2[3U], v0_2[4U] + v1_2[4U], v0_2[5U] + v1_2[5U]);
}

void change_0(inout Layer_0 layer_0, uint at_0)
{
    layer_0.scale_0[at_0] = layer_0.scale_0[at_0] + 1.0;
    layer_0.small_0 = x2B_0(layer_0.small_0, _S5);
}

void store_0(float this_0[8], int byteOffset16ByteAligned_1)
{
    uint _S6 = uint(byteOffset16ByteAligned_1);
    bytes_0._data[_S6 / 4U] = floatBitsToUint(this_0[0U]);
    bytes_0._data[(_S6 + 4U) / 4U] = floatBitsToUint(this_0[1U]);
    bytes_0._data[(_S6 + 8U) / 4U] = floatBitsToUint(this_0[2U]);
    bytes_0._data[(_S6 + 12U) / 4U] = floatBitsToUint(this_0[3U]);
    bytes_0._data[(_S6 + 16U) / 4U] = floatBitsToUint(this_0[4U]);
    bytes_0._data[(_S6 + 20U) / 4U] = floatBitsToUint(this_0[5U]);
    bytes_0._data[(_S6 + 24U) / 4U] = floatBitsToUint(this_0[6U]);
    bytes_0._data[(_S6 + 28U) / 4U] = floatBitsToUint(this_0[7U]);
}

void store_1(float16_t this_1[6], int byteOffset16ByteAligned_2)
{
    uint _S7 = uint(byteOffset16ByteAligned_2);
    float16_t _S8 = this_1[0U];
    bytes_1._data[_S7 / 2U] = _S8;
    float16_t _S9 = this_1[1U];
    uint _S10 = _S7 + 2U;
    bytes_1._data[_S10 / 2U] = _S9;
    float16_t _S11 = this_1[2U];
    uint _S12 = _S7 + 4U;
    bytes_1._data[_S12 / 2U] = _S11;
    float16_t _S13 = this_1[3U];
    uint _S14 = _S7 + 6U;
    bytes_1._data[_S14 / 2U] = _S13;
    float16_t _S15 = this_1[4U];
    uint _S16 = _S7 + 8U;
    bytes_1._data[_S16 / 2U] = _S15;
    float16_t _S17 = this_1[5U];
    uint _S18 = _S7 + 10U;
    bytes_1._data[_S18 / 2U] = _S17;
}

float[8] x2D_1(float v0_3[8])
{
    return float[8](-v0_3[0U], -v0_3[1U], -v0_3[2U], -v0_3[3U], -v0_3[4U], -v0_3[5U], -v0_3[6U], -v0_3[7U]);
}

void store_2(float this_2[8], int byteOffset16ByteAligned_3)
{
    uint _S19 = uint(byteOffset16ByteAligned_3);
    seen_0._data[_S19 / 4U] = floatBitsToUint(this_2[0U]);
    seen_0._data[(_S19 + 4U) / 4U] = floatBitsToUint(this_2[1U]);
    seen_0._data[(_S19 + 8U) / 4U] = floatBitsToUint(this_2[2U]);
    seen_0._data[(_S19 + 12U) / 4U] = floatBitsToUint(this_2[3U]);
    seen_0._data[(_S19 + 16U) / 4U] = floatBitsToUint(this_2[4U]);
    seen_0._data[(_S19 + 20U) / 4U] = floatBitsToUint(this_2[5U]);
    seen_0._data[(_S19 + 24U) / 4U] = floatBitsToUint(this_2[6U]);
    seen_0._data[(_S19 + 28U) / 4U] = floatBitsToUint(this_2[7U]);
}

void store_3(float this_3[8], int byteOffset16ByteAligned_4)
{
    int i_0 = 0;
    for(;;)
    {
        if(!(i_0 < 8))
        {
            break;
        }
        list_0._data[uint(byteOffset16ByteAligned_4) / 4U + uint(i_0)] = this_3[i_0];
        i_0 = i_0 + 1;
    }
}

int[8] x25_0(int v0_4[8], int v1_3[8])
{
    int _S20 = v0_4[0U];
    int _S21 = v1_3[0U];
    int _S22 = v0_4[1U];
    int _S23 = v1_3[1U];
    int _S24 = v0_4[2U];
    int _S25 = v1_3[2U];
    int _S26 = v0_4[3U];
    int _S27 = v1_3[3U];
    int _S28 = v0_4[4U];
    int _S29 = v1_3[4U];
    int _S30 = v0_4[5U];
    int _S31 = v1_3[5U];
    int _S32 = v0_4[6U];
    int _S33 = v1_3[6U];
    int _S34 = v0_4[7U];
    int _S35 = v1_3[7U];
    return int[8](_S20 - _S21 * (_S20 / _S21), _S22 - _S23 * (_S22 / _S23), _S24 - _S25 * (_S24 / _S25), _S26 - _S27 * (_S26 / _S27), _S28 - _S29 * (_S28 / _S29), _S30 - _S31 * (_S30 / _S31), _S32 - _S33 * (_S32 / _S33), _S34 - _S35 * (_S34 / _S35));
}

void store_4(int this_4[8], int byteOffset16ByteAligned_5)
{
    uint _S36 = uint(byteOffset16ByteAligned_5);
    bytes_0._data[_S36 / 4U] = uint(this_4[0U]);
    bytes_0._data[(_S36 + 4U) / 4U] = uint(this_4[1U]);
    bytes_0._data[(_S36 + 8U) / 4U] = uint(this_4[2U]);
    bytes_0._data[(_S36 + 12U) / 4U] = uint(this_4[3U]);
    bytes_0._data[(_S36 + 16U) / 4U] = uint(this_4[4U]);
    bytes_0._data[(_S36 + 20U) / 4U] = uint(this_4[5U]);
    bytes_0._data[(_S36 + 24U) / 4U] = uint(this_4[6U]);
    bytes_0._data[(_S36 + 28U) / 4U] = uint(this_4[7U]);
}

bool _before_0(int this_5[8], int other_0[8], bool same_0)
{
    int i_1 = 0;
    for(;;)
    {
        if(!(i_1 < 8))
        {
            break;
        }
        if(this_5[i_1] < other_0[i_1])
        {
            return true;
        }
        if(this_5[i_1] > other_0[i_1])
        {
            return false;
        }
        i_1 = i_1 + 1;
    }
    return same_0;
}

bool lessThan_0(int this_6[8], int other_1[8])
{
    return _before_0(this_6, other_1, false);
}

float[8] x24init_1()
{
    return float[8](0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
}

float[8] x24init_2(Tuplex3Cfloatx2Cx20floatx2Cx20floatx2Cx20floatx2Cx20floatx2Cx20floatx2Cx20floatx2Cx20floatx3E_0 args_1)
{
    return float[8](args_1.value0_1, args_1.value1_1, args_1.value2_1, args_1.value3_1, args_1.value4_1, args_1.value5_1, args_1.value6_0, args_1.value7_0);
}

layout(local_size_x = 8, local_size_y = 1, local_size_z = 1) in;
void main()
{
    float x_1[8] = load_0(32);
    Layer_0 layer_1;
    layer_1.scale_0 = x2D_0(x2F_0(activate_0(x_1), _S37), x_1);
    layer_1.small_0 = x24init_0(Tuplex3Chalfx2Cx20halfx2Cx20halfx2Cx20halfx2Cx20halfx2Cx20halfx3E_0(1.0HF, 2.0HF, 3.0HF, 4.0HF, 5.0HF, float16_t(gl_GlobalInvocationID.x)));
    change_0(layer_1, gl_GlobalInvocationID.x & 7U);
    store_0(layer_1.scale_0, 64);
    store_1(layer_1.small_0, 128);
    store_2(x2D_1(x_1), 0);
    store_3(float[8](exp(x_1[0U]), exp(x_1[1U]), exp(x_1[2U]), exp(x_1[3U]), exp(x_1[4U]), exp(x_1[5U]), exp(x_1[6U]), exp(x_1[7U])), 16);
    int whole_0[8] = int[8](int(x_1[0U]), int(x_1[1U]), int(x_1[2U]), int(x_1[3U]), int(x_1[4U]), int(x_1[5U]), int(x_1[6U]), int(x_1[7U]));
    store_4(x25_0(whole_0, _S38), 256);
    float _S39;
    if(lessThan_0(whole_0, _S38))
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
        float this_7[8] = float[8](tanh(x_1[0U]), tanh(x_1[1U]), tanh(x_1[2U]), tanh(x_1[3U]), tanh(x_1[4U]), tanh(x_1[5U]), tanh(x_1[6U]), tanh(x_1[7U]));
        int i_2 = 0;
        for(;;)
        {
            if(!(i_2 < 8))
            {
                break;
            }
            shared_list_0[16U + uint(i_2)] = this_7[i_2];
            i_2 = i_2 + 1;
        }
    }
    controlBarrier(gl_ScopeWorkgroup, gl_ScopeWorkgroup, gl_StorageSemanticsShared, gl_SemanticsAcquireRelease);
    float result_0[8] = x24init_1();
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
    float table_0[8] = x24init_2(Tuplex3Cfloatx2Cx20floatx2Cx20floatx2Cx20floatx2Cx20floatx2Cx20floatx2Cx20floatx2Cx20floatx3E_0(1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0));
    list_0._data[2] = table_0[gl_GlobalInvocationID.x & 7U];
}
