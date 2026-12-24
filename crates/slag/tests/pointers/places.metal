#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Item_natural_0
{
    int count_0;
    packed_float3 place_0;
    array<int, int(4)> all_0;
};

struct GlobalParams_0
{
    packed_float3 device* places_0;
    array<packed_float3, int(2)> device* pairs_0;
    Item_natural_0 device* items_0;
};

[[kernel]] void compute_main(uint3 id_0 [[thread_position_in_grid]], Item_natural_0 device* buffer_0 [[buffer(1)]], float device* result_0 [[buffer(2)]], GlobalParams_0 constant* globalParams_0 [[buffer(0)]])
{
    threadgroup array<int, int(16)> shared_0;
    result_0[int(0)] = float3(*(globalParams_0->places_0 + id_0.x)).y + float3((*(globalParams_0->pairs_0 + id_0.x))[int(1)]).z;
    (globalParams_0->items_0 + id_0.x)->place_0 = float3(*(globalParams_0->places_0 + int(2)));
    *(&globalParams_0->items_0->all_0[int(1)] + id_0.y) = int(4);
    buffer_0[id_0.x].all_0[3U] = int(5);
    uint _S2 = 0U;
    for(;;)
    {
        if(!(_S2 < 8U))
        {
            break;
        }
        shared_0[_S2] = int(3);
        _S2 = _S2 + 1U;
    }
    result_0[int(1)] = float(shared_0[id_0.x == 0U ? 0U : 8U]);
}
