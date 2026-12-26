#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

constant array<float, int(3)> scales_0 = array<float, int(3)>{ 1.0f, 2.0f, 4.0f };

constant array<float2, int(3)> kernel_0 = array<float2, int(3)>{ float2(0.0f, 1.0f), float2(1.0f, 0.0f), float2(1.0f) };

constant array<half, int(6)> bones_weights_0 = array<half, int(6)>{ 0.5h, 0.25h, 0.25h, 1.0h, 0.0h, 0.0h };

constant array<bool, int(2)> bones_isFixed_0 = array<bool, int(2)>{ true, false };

constant array<float3, int(2)> bones_at_0 = array<float3, int(2)>{ float3(1.0f, 2.0f, 3.0f), float3(4.0f, 5.0f, 6.0f) };

struct Bone_0
{
    array<half, int(3)> weights_0;
    bool isFixed_0;
    float3 at_0;
};

constant array<float, int(4)> _S3 = array<float, int(4)>{ 1.0f, 2.0f, 3.0f, 4.0f };

template<typename T>
T copy_constant_0(constant const T& from)
{
    return from;
}

constant array<float, int(4)> _S4 = array<float, int(4)>{ 5.0f, 6.0f, 7.0f, 8.0f };

constant array<float, int(2)> _S5 = array<float, int(2)>{ 1.0f, 2.0f };

constant array<float, int(2)> _S6 = array<float, int(2)>{ 3.0f, 4.0f };

__attribute__((noinline))
float sum_0(Bone_0 b_0)
{
    float _S1;
    if(b_0.isFixed_0)
    {
        _S1 = b_0.at_0.x;
    }
    else
    {
        _S1 = float(b_0.weights_0[int(0)] + b_0.weights_0[int(1)] + b_0.weights_0[int(2)]);
    }
    return _S1;
}

[[kernel]] void search(uint3 id_0 [[thread_position_in_grid]], float device* o_0 [[buffer(0)]])
{
    uint i_0 = id_0.x;
    uint k_0 = id_0.y;
    array<float, int(4)> steps_0;
    if(i_0 == 0U)
    {
        steps_0 = copy_constant_0(_S3);
    }
    else
    {
        steps_0 = copy_constant_0(_S4);
    }
    array<float, int(2)> steep_0 = _S5;
    uint n_0 = 0U;
    for(;;)
    {
        if(!(n_0 < k_0))
        {
            break;
        }
        steep_0 = copy_constant_0(_S6);
        n_0 = n_0 + 1U;
    }
    uint _S7 = 8U * i_0;
    uint _S8 = i_0 % 2U;
    uint _S9 = k_0 % 3U;
    o_0[_S7] = float(bones_weights_0[_S8 * 3U + _S9]);
    uint _S10 = _S7 + 1U;
    float _S11;
    if(bones_isFixed_0[_S8])
    {
        _S11 = bones_at_0[k_0 % 2U][i_0 % 3U];
    }
    else
    {
        _S11 = scales_0[_S9];
    }
    o_0[_S10] = _S11;
    o_0[_S7 + 2U] = kernel_0[(i_0 + k_0) % 3U].y;
    o_0[_S7 + 3U] = steps_0[k_0 % 4U];
    uint _S12 = k_0 % 2U;
    o_0[_S7 + 4U] = steep_0[_S12];
    uint _S13 = _S12 * 3U;
    o_0[_S7 + 5U] = sum_0(Bone_0{ array<half, int(3)>{ bones_weights_0[_S13], bones_weights_0[_S13 + 1U], bones_weights_0[_S13 + 2U] }, bones_isFixed_0[_S12], bones_at_0[_S12] });
    o_0[_S7 + 6U] = 1.0f;
}
