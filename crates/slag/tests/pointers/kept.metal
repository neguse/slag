#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

[[kernel]] void compute_main(uint3 id_0 [[threadgroup_position_in_grid]], int device* result_0 [[buffer(0)]])
{
    threadgroup array<int, int(8)> slots_0;
    int n_0 = int(id_0.x);
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < int(8)))
        {
            break;
        }
        slots_0[i_0] = i_0 * int(10);
        i_0 = i_0 + int(1);
    }
    int i_1 = n_0 + int(1);
    uint _S2;
    int p_0;
    if(n_0 == int(0))
    {
        _S2 = 3U;
        p_0 = int(1);
    }
    else
    {
        _S2 = uint(i_1);
        p_0 = int(0);
    }
    int p_1 = int(0);
    uint _S3 = _S2;
    int p_2 = p_0;
    int i_2 = int(4);
    for(;;)
    {
        if(!(i_2 < int(7)))
        {
            break;
        }
        int p_3 = p_2 + int(1);
        p_1 = p_1 + (slots_0[i_2] + p_3);
        _S3 = uint(i_2);
        p_2 = p_3;
        i_2 = i_2 + int(1);
    }
    result_0[int(0)] = p_1;
    result_0[int(1)] = slots_0[_S3] + p_2 + p_2 * int(100);
    uint _S4 = n_0 > int(1) ? 1U : 2U;
    slots_0[_S4] = slots_0[_S4] + int(1);
    result_0[int(2)] = slots_0[int(2)];
    int i_3 = n_0 + int(5);
    uint _S5;
    if(i_3 > int(3))
    {
        _S5 = uint(i_3);
    }
    else
    {
        _S5 = 0U;
    }
    slots_0[_S5] = int(7);
    result_0[int(3)] = slots_0[int(5)];
    uint _S6;
    if(n_0 > int(3))
    {
        _S6 = uint(n_0);
    }
    else
    {
        _S6 = 0U;
    }
    result_0[int(4)] = slots_0[_S4] + slots_0[_S6];
}
