#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

[[kernel]] void main_0(uint3 SV_DispatchThreadID_0 [[thread_position_in_grid]], int device* numbers_0 [[buffer(0)]])
{
    uint _S2 = SV_DispatchThreadID_0.x;
    bool never_0 = ((_S2 * (_S2 + 1U)) & 1U) != 0U;
    int i_0 = int(0);
    for(;;)
    {
        if(never_0 || !(i_0 < int(10)))
        {
            break;
        }
        numbers_0[int(5)] = int(uint(numbers_0[int(5)]) + uint(i_0));
        bool _S3 = i_0 == int(3);
        int _S4;
        for(;;)
        {
            if(_S3)
            {
                if(numbers_0[int(0)] == int(5))
                {
                    if(numbers_0[int(1)] == int(6))
                    {
                        _S4 = int(1);
                        break;
                    }
                    numbers_0[int(2)] = int(1);
                }
                else
                {
                    numbers_0[int(3)] = int(2);
                }
                numbers_0[int(4)] = i_0;
                _S4 = i_0;
                break;
            }
            else
            {
                _S4 = int(4);
                break;
            }
        }
        i_0 = i_0 + _S4;
    }
}
