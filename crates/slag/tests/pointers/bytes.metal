#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Two_0
{
    uint a_0;
    ushort b_0;
    ushort c_0;
};

[[kernel]] void compute_main(uint3 id_0 [[threadgroup_position_in_grid]], uint device* result_0 [[buffer(0)]])
{
    threadgroup array<Two_0, int(3)> pairs_0;
    threadgroup array<uint, int(4)> words_0;
    int i_0 = int(id_0.x + 1U);
    int k_0 = int(0);
    for(;;)
    {
        if(!(k_0 < int(3)))
        {
            break;
        }
        pairs_0[k_0].a_0 = uint(int(67305985) * (k_0 + int(1)));
        pairs_0[k_0].b_0 = ushort(int(1541) + k_0);
        pairs_0[k_0].c_0 = ushort(int(2055) - k_0);
        k_0 = k_0 + int(1);
    }
    uchar threadgroup* p_0 = ((uchar threadgroup*)&pairs_0);
    result_0[int(0)] = uint(*(p_0 + int(0)));
    pairs_0[int(0)].a_0 = 7U;
    result_0[int(1)] = uint(*p_0);
    *p_0 = uchar(9);
    result_0[int(2)] = pairs_0[int(0)].a_0;
    uint _S2 = 8U * uint(i_0);
    *(p_0 + int(_S2 + 5U)) = uchar(171);
    result_0[int(3)] = uint(pairs_0[i_0].b_0);
    Two_0 threadgroup* q_0 = ((Two_0 threadgroup*)(p_0 + int(_S2)));
    q_0->a_0 = 100U;
    result_0[int(4)] = pairs_0[i_0].a_0;
    pairs_0[i_0].c_0 = ushort(5);
    result_0[int(5)] = uint(q_0->c_0);
    ushort threadgroup* w_0 = ((ushort threadgroup*)&words_0[int(0)]);
    int k_1 = int(0);
    for(;;)
    {
        if(!(k_1 < int(8)))
        {
            break;
        }
        *(w_0 + k_1) = ushort(k_1 + int(1));
        k_1 = k_1 + int(1);
    }
    result_0[int(6)] = words_0[i_0];
}
