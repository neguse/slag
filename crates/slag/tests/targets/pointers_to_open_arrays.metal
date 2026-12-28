#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Mesh_natural_0
{
    array<packed_float4, int(4)> turn_0;
    uint count_0;
};

struct Scene_0
{
    Mesh_natural_0 device* mesh_0;
    packed_float3 device* places_0;
};

struct Vertex_natural_0
{
    packed_float3 place_0;
    packed_float2 uv_0;
};

[[kernel]] void main_0(uint3 id_0 [[thread_position_in_grid]], Scene_0 constant* scene_0 [[buffer(0)]])
{
    if(!(id_0.x >= scene_0->mesh_0->count_0))
    {
        Vertex_natural_0 device* _S2 = ((Vertex_natural_0 device*)(((uint device*)scene_0->mesh_0) + 17U));
        Vertex_natural_0 device* _S3 = (_S2 + id_0.x);
        Mesh_natural_0 device* _S4 = scene_0->mesh_0;
        *(scene_0->places_0 + id_0.x) = (float4(float3(_S3->place_0), 1.0f) * matrix<float,int(4),int(4)>(float4(_S4->turn_0[0U]), float4(_S4->turn_0[1U]), float4(_S4->turn_0[2U]), float4(_S4->turn_0[3U]))).xyz + float3(float2((_S2 + int(0))->uv_0).x);
        _S3->uv_0.y = 0.0f;
    }
}
