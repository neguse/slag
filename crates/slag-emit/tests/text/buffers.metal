#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Inner_0
{
    float3 a_0;
};

struct Cb_natural_0
{
    array<float4, int(4)> weights_0;
    Inner_0 inner_0;
    packed_float3 tint_0;
    uint flag_0;
    float2 last_0;
};

struct Item_natural_0
{
    packed_float3 pos_0;
    uint id_0;
    float2 uv_0;
    array<uint, int(2)> pad_0;
};

struct Push_0
{
    float4 offset_0;
};

float weight_0(int i_0, Cb_natural_0 constant* cb_0)
{
    return cb_0->weights_0[i_0].x;
}

[[kernel]] void main_cs(Cb_natural_0 constant* cb_0 [[buffer(0)]], Item_natural_0 device* items_0 [[buffer(1)]], const uint device* reads_0 [[buffer(2)]], uint device* raw_0 [[buffer(3)]], Push_0 constant* push_0 [[buffer(4)]], const uint device* ids_0 [[buffer(5)]])
{
    uint _S2 = uint3(*(const packed_uint3 device*)((const uchar device*)ids_0 + 0U)).x;
    items_0[_S2].pos_0 = float3(items_0[_S2].pos_0) + (cb_0->inner_0.a_0 + float3(cb_0->tint_0));
    items_0[_S2].pos_0.y = weight_0(int(_S2), cb_0);
    uint _S3 = reads_0[_S2];
    items_0[_S2].id_0 = _S3;
    uint _S4 = _S2 + 1U;
    items_0[_S4].pos_0 = float3(items_0[_S2].pos_0);
    items_0[_S4].id_0 = items_0[_S2].id_0;
    items_0[_S4].uv_0 = items_0[_S2].uv_0;
    Item_natural_0 _S5 = Item_natural_0{ float3(1.0f, 2.0f, 3.0f), _S3, float2(0.0f) };
    uint _S6 = _S2 + 2U;
    items_0[_S6].pos_0 = float3(_S5.pos_0);
    items_0[_S6].id_0 = _S5.id_0;
    items_0[_S6].uv_0 = _S5.uv_0;
    uint _S7 = *(uint device*)((uchar device*)raw_0 + 16U);
    *(packed_float3 device*)((uchar device*)raw_0 + 48U) = float3(*(packed_float3 device*)((uchar device*)raw_0 + 32U)) + float3(*(float device*)((uchar device*)raw_0 + _S7));
    *(uint device*)((uchar device*)raw_0 + 64U) = _S7;
    *(packed_float4 device*)((uchar device*)raw_0 + 80U) = push_0->offset_0;
}
