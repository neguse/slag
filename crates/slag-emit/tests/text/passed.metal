#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

int levels_0(int a_0, int b_0)
{
    bool _S1 = a_0 < int(0);
    bool _S2 = b_0 < int(0);
    int _S3;
    if(a_0 < b_0)
    {
        _S3 = a_0;
    }
    else
    {
        if(_S1)
        {
            _S3 = b_0;
        }
        else
        {
            if(_S2)
            {
                _S3 = a_0 * b_0;
            }
            else
            {
                _S3 = a_0 + b_0;
            }
        }
    }
    return _S3;
}

int crosswise_0(int a_1, int b_1)
{
    bool _S4 = a_1 < int(0);
    int _S5;
    int _S6;
    if(a_1 < b_1)
    {
        _S5 = a_1;
        _S6 = b_1;
    }
    else
    {
        if(_S4)
        {
            _S6 = b_1;
            _S5 = a_1;
        }
        else
        {
            _S6 = a_1 * b_1;
            _S5 = b_1;
        }
    }
    return _S5 + (_S6 << int(1));
}

int search_0(int a_2, int b_2)
{
    int _S7;
    if(a_2 < b_2)
    {
        int i_0 = a_2;
        for(;;)
        {
            if(i_0 > int(9))
            {
                _S7 = i_0 - b_2;
                break;
            }
            if(i_0 == int(5))
            {
                _S7 = int(50);
                break;
            }
            i_0 = i_0 + int(1);
        }
    }
    else
    {
        _S7 = b_2;
    }
    return _S7;
}

int twice_0(int a_3, int b_3, int device* out_0)
{
    bool _S8 = a_3 < int(0);
    int _S9;
    if(a_3 < b_3)
    {
        _S9 = b_3;
    }
    else
    {
        int _S10;
        if(_S8)
        {
            _S10 = a_3 * a_3;
        }
        else
        {
            _S10 = b_3;
        }
        out_0[9U] = _S10;
        _S9 = _S10;
    }
    return _S9;
}

int chosen_0(int a_4, int b_4)
{
    bool _S11 = a_4 < b_4;
    int _S12;
    if(_S11)
    {
        _S12 = int(0);
    }
    else
    {
        if(b_4 < int(0))
        {
            _S12 = int(1);
        }
        else
        {
            _S12 = int(2);
        }
    }
    int _S13;
    if(_S11)
    {
        _S13 = b_4;
    }
    else
    {
        _S13 = b_4 > int(7) ? int(1) : int(2);
    }
    return _S12 + _S13;
}

[[kernel]] void main_cs(uint3 dispatchThreadID_0 [[thread_position_in_grid]], int device* out_0 [[buffer(0)]])
{
    uint _S15 = dispatchThreadID_0.x;
    int _S16 = int(_S15);
    int _S17 = int(dispatchThreadID_0.y);
    int _S18 = levels_0(_S16, _S17);
    int _S19 = crosswise_0(_S16, _S17);
    int _S20 = search_0(_S16, _S17);
    int _S21 = twice_0(_S16, _S17, out_0);
    out_0[_S15] = _S18 + _S19 + (_S20 + _S21) + chosen_0(_S16, _S17);
}
