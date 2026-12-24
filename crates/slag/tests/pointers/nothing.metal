#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct GlobalParams_0
{
    int kind_0;
};

struct Node_natural_0
{
    uint value_0;
    packed_float3 at_0;
    array<int, int(2)> list_0;
    Node_natural_0 device* next_0;
    array<packed_float3, int(3)> turn_0;
};

[[kernel]] void compute_main(float device* numbers_0 [[buffer(1)]], GlobalParams_0 constant* globalParams_0 [[buffer(0)]])
{
    switch(globalParams_0->kind_0)
    {
    case int(0):
        {
            numbers_0[int(0)] = float3(((Node_natural_0 device*)0)->at_0).y + float(((Node_natural_0 device*)0)->value_0) + float((((Node_natural_0 device*)0) + globalParams_0->kind_0)->list_0[globalParams_0->kind_0]);
            break;
        }
    case int(1):
        {
            ((Node_natural_0 device*)0)->turn_0[int(1)].z = 3.0f;
            ((Node_natural_0 device*)0)->at_0.zy = float2(1.0f, 2.0f);
            ((Node_natural_0 device*)0)->value_0 = ((Node_natural_0 device*)0)->value_0 + 4U;
            break;
        }
    case int(2):
        {
            numbers_0[int(1)] = float(((Node_natural_0 device*)0)->next_0->next_0->value_0 + ((Node_natural_0 device*)0)->value_0 + ((Node_natural_0 device*)0)->value_0);
            break;
        }
    case int(3):
        {
            numbers_0[int(2)] = float3(((Node_natural_0 device*)4096ULL)->at_0).x + float(*(((uint device*)0) + int(2))) + float(*((int device*)8192ULL));
            break;
        }
    case int(4):
        {
            numbers_0[int(3)] = float(((Node_natural_0 device*)0)->value_0 + 3U);
            break;
        }
    case int(5):
        {
            *((uchar device*)0) = uchar(1);
            (*((packed_float3 device*)0)).y = float(bool(*((uchar device*)0)) ? int(1) : int(2));
            numbers_0[int(4)] = float3(*(((packed_float3 device*)0) + int(1))).x;
            break;
        }
    default:
        {
            float3 _S2 = float3(((Node_natural_0 device*)0)->at_0);
            int _S3 = ((Node_natural_0 device*)0)->list_0[0U];
            int _S4 = ((Node_natural_0 device*)0)->list_0[1U];
            Node_natural_0 device* _S5 = ((Node_natural_0 device*)0)->next_0;
            float3 _S6 = float3(((Node_natural_0 device*)0)->turn_0[0U]);
            float3 _S7 = float3(((Node_natural_0 device*)0)->turn_0[1U]);
            float3 _S8 = float3(((Node_natural_0 device*)0)->turn_0[2U]);
            ((Node_natural_0 device*)0)->value_0 = ((Node_natural_0 device*)0)->value_0;
            ((Node_natural_0 device*)0)->at_0 = _S2;
            ((Node_natural_0 device*)0)->list_0[0U] = _S3;
            ((Node_natural_0 device*)0)->list_0[1U] = _S4;
            ((Node_natural_0 device*)0)->next_0 = _S5;
            ((Node_natural_0 device*)0)->turn_0[0U] = _S6;
            ((Node_natural_0 device*)0)->turn_0[1U] = _S7;
            ((Node_natural_0 device*)0)->turn_0[2U] = _S8;
            break;
        }
    }
}
