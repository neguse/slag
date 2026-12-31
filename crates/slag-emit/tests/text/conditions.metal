#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

bool near_0(float x_0, uint i_0, uint device* hits_0)
{
    return (x_0 < 0.0f) || ((hits_0[i_0] == 7U) && ((x_0 * 2.0f) < 1.0f));
}

bool touch_0(uint i_1, uint device* hits_0)
{
    uint _S1 = atomic_fetch_add_explicit((atomic_uint device*)&hits_0[i_1], 1U, memory_order_relaxed);
    return _S1 > 3U;
}

[[kernel]] void main_cs(uint device* hits_0 [[buffer(0)]], const uint device* ids_0 [[buffer(1)]])
{
    uint _S3 = *(const uint device*)((const uchar device*)ids_0 + 0U);
    bool _S4;
    if(near_0(float(_S3), _S3, hits_0))
    {
        bool _S5 = touch_0(_S3, hits_0);
        _S4 = _S5;
    }
    else
    {
        _S4 = false;
    }
    if(!(_S4 || (_S3 == 2U)))
    {
        hits_0[0U] = 9U;
    }
}
