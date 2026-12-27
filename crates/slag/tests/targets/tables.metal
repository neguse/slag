#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

constant array<float, int(3)> scales_0 = array<float, int(3)>{ 1.0f, 2.0f, 4.0f };

constant array<float2, int(3)> kernel_0 = array<float2, int(3)>{ float2(0.0f, 1.0f), float2(1.0f, 0.0f), float2(1.0f) };

constant array<array<float, int(4)>, int(2)> steps_0 = array<array<float, int(4)>, int(2)>{ array<float, int(4)>{ 1.0f, 2.0f, 3.0f, 4.0f }, array<float, int(4)>{ 5.0f, 6.0f, 7.0f, 8.0f } };

constant array<array<float, int(2)>, int(2)> steep_0 = array<array<float, int(2)>, int(2)>{ array<float, int(2)>{ 1.0f, 2.0f }, array<float, int(2)>{ 3.0f, 4.0f } };

constant array<array<float, int(3)>, int(2)> falloff_0 = array<array<float, int(3)>, int(2)>{ array<float, int(3)>{ 1.0f, 2.0f, 4.0f }, array<float, int(3)>{ 1.0f, 3.0f, 4.0f } };

constant array<half, int(6)> bones_weights_0 = array<half, int(6)>{ 0.5h, 0.25h, 0.25h, 1.0h, 0.0h, 0.0h };

constant array<bool, int(2)> bones_isFixed_0 = array<bool, int(2)>{ true, false };

constant array<float3, int(2)> bones_at_0 = array<float3, int(2)>{ float3(1.0f, 2.0f, 3.0f), float3(4.0f, 5.0f, 6.0f) };

struct Bone_0
{
    array<half, int(3)> weights_0;
    bool isFixed_0;
    float3 at_0;
};

__attribute__((noinline))
float sum_0(const Bone_0 thread& b_0)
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
    uint steps_1 = i_0 == 0U ? 0U : 1U;
    uint n_0 = 0U;
    uint steep_1 = 0U;
    for(;;)
    {
        if(!(n_0 < k_0))
        {
            break;
        }
        n_0 = n_0 + 1U;
        steep_1 = 1U;
    }
    uint falloff_1 = k_0 == 1U ? 1U : 0U;
    uint row_0 = i_0 % 2U;
    uint _S3 = 8U * i_0;
    uint _S4 = k_0 % 3U;
    uint _S5 = row_0 * 3U + _S4;
    o_0[_S3] = float(bones_weights_0[_S5]);
    uint _S6 = _S3 + 1U;
    float _S7;
    if(bones_isFixed_0[row_0])
    {
        _S7 = bones_at_0[k_0 % 2U][i_0 % 3U];
    }
    else
    {
        _S7 = scales_0[_S4];
    }
    o_0[_S6] = _S7;
    o_0[_S3 + 2U] = kernel_0[(i_0 + k_0) % 3U].y;
    o_0[_S3 + 3U] = steps_0[steps_1][k_0 % 4U];
    uint _S8 = k_0 % 2U;
    o_0[_S3 + 4U] = steep_0[steep_1][_S8];
    uint _S9 = _S8 * 3U;
    o_0[_S3 + 5U] = sum_0(Bone_0{ array<half, int(3)>{ bones_weights_0[_S9], bones_weights_0[_S9 + 1U], bones_weights_0[_S9 + 2U] }, bones_isFixed_0[_S8], bones_at_0[_S8] });
    o_0[_S3 + 6U] = 1.0f;
    o_0[_S3 + 7U] = falloff_0[falloff_1][_S4] * float(bones_weights_0[_S5]);
}
