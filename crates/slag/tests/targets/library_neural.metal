#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct InlineVector_0
{
    array<float, int(2)> data_0;
};

struct InlineVector_1
{
    array<float, int(1)> data_1;
};

struct List_0
{
    array<float, int(1)> data_2;
};

template<typename T>
T copy_0(T from)
{
    return from;
}

InlineVector_0 InlineVector_x24init_0(float value_0)
{
    return InlineVector_0{ array<float, int(2)>{ value_0, value_0 } };
}

InlineVector_1 InlineVector_x24init_1()
{
    List_0 _S1;
    int _S2 = int(0);
    for(;;)
    {
        if(!(_S2 < int(1)))
        {
            break;
        }
        _S1.data_2[_S2] = 0.0f;
        _S2 = _S2 + int(1);
    }
    return InlineVector_1{ copy_0(_S1.data_2) };
}

float BindlessAddress_operatorx5Bx5D_get_0(uint this_0, uint index_0, float device* numbers_0)
{
    return numbers_0[this_0 + index_0];
}

InlineVector_1 InlineVector_linearTransform_0(InlineVector_0 this_1, uint weightAddress_0, float device* numbers_0)
{
    InlineVector_1 output_0 = InlineVector_x24init_1();
    int row_0 = int(0);
    for(;;)
    {
        if(!(row_0 < int(1)))
        {
            break;
        }
        uint address_0 = weightAddress_0 + uint(row_0 * int(2));
        output_0.data_1[row_0] = 0.0f + this_1.data_0[int(0)] * BindlessAddress_operatorx5Bx5D_get_0(address_0, 0U, numbers_0) + this_1.data_0[int(1)] * BindlessAddress_operatorx5Bx5D_get_0(address_0, 1U, numbers_0);
        row_0 = row_0 + int(1);
    }
    return output_0;
}

InlineVector_1 InlineVector_linearTransform_1(InlineVector_0 this_2, uint weightAddress_1, uint biasAddress_0, float device* numbers_0)
{
    return InlineVector_1{ array<float, int(1)>{ InlineVector_linearTransform_0(this_2, weightAddress_1, numbers_0).data_1[int(0)] + BindlessAddress_operatorx5Bx5D_get_0(biasAddress_0, 0U, numbers_0) } };
}

[[kernel]] void computeMain(uint3 id_0 [[thread_position_in_grid]], float device* numbers_0 [[buffer(0)]])
{
    uint id_1 = id_0.x;
    atomic_fetch_add_explicit((atomic_float device*)&numbers_0[id_1], InlineVector_linearTransform_1(InlineVector_x24init_0(float(id_1)), 0U, 2U, numbers_0).data_1[int(0)], memory_order_relaxed);
}
