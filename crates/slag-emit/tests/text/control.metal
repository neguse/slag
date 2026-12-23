#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct U_0
{
    uint limit_0;
    float scale_0;
    int mode_0;
    float2 bias_0;
};

int never_0(int x_0)
{
    switch(x_0)
    {
    case int(0):
        {
            return int(1);
        }
    default:
        {
            return int(2);
        }
    }
}

uint swap_0(uint n_0)
{
    uint a_0 = 0U;
    uint b_0 = 1U;
    uint i_0 = 0U;
    uint _S1;
    uint _S2;
    for(;;)
    {
        if(i_0 >= n_0)
        {
            _S1 = a_0;
            _S2 = b_0;
            break;
        }
        if((i_0 & 1U) == 0U)
        {
            i_0 = i_0 + 1U;
            uint _S3 = a_0;
            a_0 = b_0;
            b_0 = _S3;
            continue;
        }
        uint _S4 = b_0 + 2U;
        uint _S5 = _S4 * _S4;
        if(_S5 > 100U)
        {
        }
        i_0 = i_0 + 1U;
        uint _S6 = a_0;
        a_0 = b_0;
        b_0 = _S6;
    }
    return _S1 << _S2;
}

float early_0(float x_1)
{
    if(x_1 < 0.0f)
    {
        return -x_1;
    }
    return sqrt(x_1);
}

[[kernel]] void main_cs(uint3 dispatchThreadID_0 [[thread_position_in_grid]], U_0 constant* u_0 [[buffer(0)]], float4 device* out_0 [[buffer(1)]])
{
    uint _S8 = dispatchThreadID_0.x;
    float _S9 = early_0(float(swap_0(u_0->limit_0)));
    float _S10;
    switch(never_0(u_0->mode_0))
    {
    case int(1):
    case int(3):
        {
            _S10 = _S9;
            break;
        }
    case int(2):
        {
            _S10 = 2.0f;
            break;
        }
    default:
        {
            _S10 = -1.0f;
            break;
        }
    }
    float4 v_0 = float4(0.0f);
    v_0[_S8] = _S10;
    v_0.zy = float2(0.5f, 0.25f);
    out_0[_S8] = v_0;
}
