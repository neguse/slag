#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct First_0
{
    int device* next_0;
    array<int device*, int(2)> list_0;
};

struct Second_0
{
    ulong device* next_1;
};

struct Third_0
{
    ulong device* next_2;
};

struct GlobalParams_0
{
    int device* numbers_0;
    First_0 device* first_0;
    Second_0 device* second_0;
    Third_0 device* third_0;
};

void build_0(First_0 device* a_0, Second_0 device* b_0, Third_0 device* c_0, int device* data_0)
{
    a_0->next_0 = data_0;
    a_0->list_0[int(1)] = (data_0 + int(1));
    b_0->next_1 = (ulong device*)&a_0->next_0;
    c_0->next_2 = (ulong device*)&b_0->next_1;
}

int follow_0(Third_0 device* c_1)
{
    return *((int device*)*((ulong device*)*c_1->next_2));
}

int second_of_0(ulong device* list_1)
{
    return *((int device*)*(list_1 + int(1)));
}

[[kernel]] void compute_main(GlobalParams_0 constant* globalParams_0 [[buffer(0)]])
{
    build_0(globalParams_0->first_0, globalParams_0->second_0, globalParams_0->third_0, globalParams_0->numbers_0);
    First_0 device* _S2 = globalParams_0->first_0;
    *(globalParams_0->numbers_0 + int(0)) = int(uint(follow_0(globalParams_0->third_0)) + uint(second_of_0((ulong device*)&_S2->list_0[int(0)])));
    globalParams_0->second_0->next_1 = ((ulong device*)&_S2->list_0[int(0)] + int(1));
}
