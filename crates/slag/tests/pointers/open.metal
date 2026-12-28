#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct GlobalParams_0
{
    int device* numbers_0;
    array<array<packed_float4, int(3)>, int(2)> device* pairs_0;
    ulong device* deep_0;
};

void put_0(int device* to_0, int i_0)
{
    *(to_0 + i_0) = int(7);
}

[[kernel]] void compute_main(uint3 id_0 [[thread_position_in_grid]], ulong device* list_0 [[buffer(1)]], int device* result_0 [[buffer(2)]], GlobalParams_0 constant* globalParams_0 [[buffer(0)]])
{
    int device* threadgroup shared_pointer_0;
    result_0[int(0)] = int(uint(*(globalParams_0->numbers_0 + id_0.y)) + uint(*(((int device*)(((int device*)globalParams_0->numbers_0) + int(1))) + id_0.y)));
    result_0[int(1)] = int((*(globalParams_0->pairs_0 + id_0.x))[int(1)][int(2)].w);
    put_0(((int device*)*globalParams_0->deep_0), int(2));
    put_0(((int device*)list_0[int(1)]), int(3));
    int device* _S2;
    if(id_0.x > 1U)
    {
        _S2 = globalParams_0->numbers_0;
    }
    else
    {
        _S2 = ((int device*)list_0[int(0)]);
    }
    shared_pointer_0 = _S2;
    put_0(((int device*)(((int device*)shared_pointer_0) + id_0.y)), int(4));
}
