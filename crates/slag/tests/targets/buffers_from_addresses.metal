#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct GlobalParams_0
{
    ulong scene_0;
    ulong points_0;
};

struct Scene_0
{
    uchar isLit_0;
    array<float3, int(3)> turn_0;
    array<float3, int(8)> corners_0;
};

[[kernel]] void move(uint3 id_0 [[thread_position_in_grid]], GlobalParams_0 constant* globalParams_0 [[buffer(0)]])
{
    Scene_0 constant* _S2 = (reinterpret_cast<Scene_0 constant*>((globalParams_0->scene_0)));
    packed_float3 device* _S3 = (reinterpret_cast<packed_float3 device*>((globalParams_0->points_0)));
    if(bool(_S2->isLit_0))
    {
        _S3[id_0.x] = (float3(_S3[id_0.x]) + _S2->corners_0[id_0.y]) * matrix<float,int(3),int(3)>(_S2->turn_0[0U], _S2->turn_0[1U], _S2->turn_0[2U]);
    }
}
