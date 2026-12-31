#version 450

struct Inner_0
{
    vec3 a_0;
};

struct Cb_0
{
    float weights_0[4];
    Inner_0 inner_0;
    vec3 tint_0;
    uint flag_0;
    vec2 last_0;
};

layout(binding = 0)
layout(std140) uniform block_Cb_0
{
    float weights_0[4];
    Inner_0 inner_0;
    vec3 tint_0;
    uint flag_0;
    vec2 last_0;
} cb_0;

struct Item_0
{
    vec3 pos_0;
    uint id_0;
    vec2 uv_0;
};

layout(std430, binding = 1) buffer StructuredBuffer_Item_t_0
{
    Item_0 _data[];
} items_0;

layout(std430, binding = 2) readonly buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} reads_0;

layout(std430, binding = 3) buffer ByteAddressBuffer_0
{
    uint _data[];
} raw_0;

struct Push_0
{
    vec4 offset_0;
};

layout(push_constant)
layout(std430) uniform block_Push_0
{
    vec4 offset_0;
} push_0;

layout(std430, binding = 4) readonly buffer ByteAddressBuffer_1
{
    uint _data[];
} ids_0;

float weight_0(int i_0)
{
    return cb_0.weights_0[i_0];
}

layout(local_size_x = 8, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint _S1 = uvec3(ids_0._data[0U], ids_0._data[1U], ids_0._data[2U]).x;
    items_0._data[_S1].pos_0 = items_0._data[_S1].pos_0 + (cb_0.inner_0.a_0 + cb_0.tint_0);
    items_0._data[_S1].pos_0.y = weight_0(int(_S1));
    uint _S2 = reads_0._data[_S1];
    items_0._data[_S1].id_0 = _S2;
    uint _S3 = _S1 + 1U;
    items_0._data[_S3].pos_0 = items_0._data[_S1].pos_0;
    items_0._data[_S3].id_0 = items_0._data[_S1].id_0;
    items_0._data[_S3].uv_0 = items_0._data[_S1].uv_0;
    Item_0 _S4 = Item_0(vec3(1.0, 2.0, 3.0), _S2, vec2(0.0));
    uint _S5 = _S1 + 2U;
    items_0._data[_S5].pos_0 = _S4.pos_0;
    items_0._data[_S5].id_0 = _S4.id_0;
    items_0._data[_S5].uv_0 = _S4.uv_0;
    uint _S6 = raw_0._data[4U];
    vec3 _S7 = vec3(uintBitsToFloat(raw_0._data[8U]), uintBitsToFloat(raw_0._data[9U]), uintBitsToFloat(raw_0._data[10U])) + uintBitsToFloat(raw_0._data[_S6 / 4U]);
    raw_0._data[12U] = floatBitsToUint(_S7.x);
    raw_0._data[13U] = floatBitsToUint(_S7.y);
    raw_0._data[14U] = floatBitsToUint(_S7.z);
    raw_0._data[16U] = _S6;
    vec4 _S8 = push_0.offset_0;
    raw_0._data[20U] = floatBitsToUint(_S8.x);
    raw_0._data[21U] = floatBitsToUint(_S8.y);
    raw_0._data[22U] = floatBitsToUint(_S8.z);
    raw_0._data[23U] = floatBitsToUint(_S8.w);
}
