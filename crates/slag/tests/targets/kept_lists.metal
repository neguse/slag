#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct List_0
{
    array<float, int(4)> data_0;
};

struct List_1
{
    array<float, int(3)> data_1;
};

struct Light_0
{
    int kind_0;
    float3 at_2;
};

struct Lights_0
{
    float scale_0;
    array<Light_0, int(2)> all_0;
};

struct List_2
{
    array<Light_0, int(2)> data_2;
};

template<typename T>
T copy_0(T from)
{
    return from;
}

__attribute__((noinline))
void add_0(List_0 thread* numbers_0, uint k_0, float x_0, List_1 thread* offsets_0)
{
    numbers_0->data_0[k_0] = numbers_0->data_0[k_0] + x_0;
    uint _S1 = k_0 % 3U;
    offsets_0->data_1[_S1] = offsets_0->data_1[_S1] + x_0;
}

__attribute__((noinline))
float at_0(const List_0 thread& numbers_1, uint k_1, List_1 thread* offsets_0)
{
    return numbers_1.data_0[k_1] + offsets_0->data_1[k_1 % 3U];
}

__attribute__((noinline))
Lights_0 near_0(float3 at_1)
{
    List_2 l_0;
    float l_1 = at_1.x;
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < int(2)))
        {
            break;
        }
        l_0.data_2[i_0].kind_0 = i_0;
        l_0.data_2[i_0].at_2 = at_1 * float3(float(i_0));
        i_0 = i_0 + int(1);
    }
    return Lights_0{ l_1, copy_0(l_0.data_2) };
}

[[kernel]] void search(uint3 id_0 [[thread_position_in_grid]], float device* result_0 [[buffer(0)]])
{
    List_1 offsets_0 = List_1{ array<float, int(3)>{ 0.5f, 1.0f, 2.0f } };
    List_0 numbers_2 = List_0{ array<float, int(4)>{ 1.0f, 2.0f, 3.0f, 4.0f } };
    if(id_0.y == 1U)
    {
        numbers_2.data_0[int(1)] = 9.0f;
    }
    add_0(&numbers_2, id_0.x, 0.25f, &offsets_0);
    result_0[int(0)] = at_0(copy_0(numbers_2), id_0.z, &offsets_0);
    List_2 first_0 = List_2{ copy_0(near_0(float3(id_0)).all_0) };
    List_2 second_0 = copy_0(first_0);
    second_0.data_2[int(1)].kind_0 = int(7);
    result_0[int(1)] = first_0.data_2[id_0.x].at_2.y + float(second_0.data_2[id_0.x].kind_0);
    array<float4, int(3)> corners_0 = array<float4, int(3)>{ float4(float(id_0.x)), float4(float(id_0.y)), float4(float(id_0.z)) };
    result_0[int(2)] = corners_0[id_0.x].w;
}
