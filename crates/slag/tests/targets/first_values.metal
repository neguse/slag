#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

constant matrix<float,int(3),int(3)> corner_0 = matrix<float,int(3),int(3)>(float3(1.0f, 2.0f, 3.0f), float3(5.0f, 6.0f, 7.0f), float3(9.0f, 10.0f, 11.0f));

constant float3 row_0 = float3(5.0f, 6.0f, 7.0f);

constant array<float, int(6)> table_0 = array<float, int(6)>{ 0.0f, 1.0f, 4.0f, 9.0f, -1.0f, 25.0f };

struct Light_0
{
    float3 color_0;
    matrix<float,int(2),int(2)> turn_0;
};

[[kernel]] void fill(uint3 id_0 [[thread_position_in_grid]], float device* o_0 [[buffer(0)]])
{
    Light_0 light_0 = Light_0{ float3(6.0f, 4.0f, 4.0f), matrix<float,int(2),int(2)>(float2(2.0f, 0.0f), float2(2.0f)) };
    int length_0 = int(5);
    uint i_0 = id_0.x;
    uint _S2 = i_0 % 3U;
    light_0.color_0[_S2] = light_0.color_0[_S2] + corner_0[_S2].z;
    uint _S3 = 4U * i_0;
    o_0[_S3] = light_0.color_0.y + light_0.turn_0[i_0 & 1U].x;
    o_0[_S3 + 1U] = row_0[_S2];
    o_0[_S3 + 2U] = table_0[i_0 % 6U];
    o_0[_S3 + 3U] = float(length_0);
}
