#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Paint_natural_0
{
    packed_float2 uv_0;
    int count_0;
};

struct Held_0
{
    float first_0;
    Paint_natural_0 device* paint_0;
    float last_0;
};

struct Held_1
{
    float first_1;
    Paint_natural_0 device* paint_1;
    float last_1;
};

struct GlobalParams_0
{
    Paint_natural_0 device* loose_0;
    int device* beside_0;
};

Paint_natural_0 device* find_0(uint i_0, const Held_0 device* held_0)
{
    if(held_0[i_0].last_0 > 0.0f)
    {
        return held_0[i_0].paint_0;
    }
    return ((Paint_natural_0 device*)0);
}

[[kernel]] void compute_main(uint3 id_0 [[thread_position_in_grid]], Held_1 constant* block_0 [[buffer(1)]], const Held_0 device* held_0 [[buffer(2)]], Held_0 device* kept_0 [[buffer(3)]], float device* result_0 [[buffer(4)]], GlobalParams_0 constant* globalParams_0 [[buffer(0)]])
{
    Paint_natural_0 device* paint_2 = globalParams_0->loose_0;
    float sum_0;
    if(ulong(paint_2) != 0ULL)
    {
        sum_0 = 0.0f + float2(paint_2->uv_0).x;
    }
    else
    {
        sum_0 = 0.0f;
    }
    int device* number_0 = globalParams_0->beside_0;
    float sum_1;
    if(ulong(number_0) != 0ULL)
    {
        sum_1 = sum_0 + float(*number_0);
    }
    else
    {
        sum_1 = sum_0;
    }
    Paint_natural_0 device* paint_3 = block_0->paint_1;
    float sum_2;
    if(ulong(paint_3) != 0ULL)
    {
        sum_2 = sum_1 + (float2(paint_3->uv_0).y + block_0->last_1);
    }
    else
    {
        sum_2 = sum_1;
    }
    Paint_natural_0 device* found_0 = find_0(id_0.x, held_0);
    float sum_3;
    if(ulong(found_0) != 0ULL)
    {
        sum_3 = sum_2 + float(found_0->count_0);
    }
    else
    {
        sum_3 = sum_2;
    }
    kept_0[int(0)].first_0 = sum_3;
    kept_0[int(0)].paint_0 = ((Paint_natural_0 device*)0);
    kept_0[int(0)].last_0 = 2.0f;
    kept_0[int(1)].first_0 = sum_3;
    kept_0[int(1)].paint_0 = found_0;
    kept_0[int(1)].last_0 = 2.0f;
    result_0[id_0.x] = sum_3;
}
