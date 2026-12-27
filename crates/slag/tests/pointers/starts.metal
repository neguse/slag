#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Node_natural_0
{
    uint value_0;
    array<packed_float3, int(3)> turn_0;
    Node_natural_0 device* next_0;
};

struct Holder_0
{
    Node_natural_0 device* first_0;
    int count_0;
};

constant array<Holder_0, int(2)> table_0 = array<Holder_0, int(2)>{ Holder_0{ ((Node_natural_0 device*)0), int(4) }, Holder_0{ ((Node_natural_0 device*)0), int(5) } };

struct List_0
{
    array<Node_natural_0 device*, int(2)> data_0;
};

struct GlobalParams_0
{
    Node_natural_0 device* start_0;
    int k_0;
};

void step_0(Holder_0 thread* held_0, List_0 thread* nodes_0, GlobalParams_0 constant* globalParams_0)
{
    if(ulong(held_0->first_0) == 0ULL)
    {
        held_0->first_0 = globalParams_0->start_0;
        held_0->count_0 = int(uint(held_0->count_0) + 1U);
    }
    else
    {
        nodes_0->data_0[globalParams_0->k_0] = held_0->first_0->next_0;
    }
}

[[kernel]] void compute_main(uint device* result_0 [[buffer(1)]], GlobalParams_0 constant* globalParams_0 [[buffer(0)]])
{
    Holder_0 held_0 = Holder_0{ ((Node_natural_0 device*)0), int(3) };
    List_0 nodes_0 = List_0{ array<Node_natural_0 device*, int(2)>{ ((Node_natural_0 device*)0), ((Node_natural_0 device*)0) } };
    step_0(&held_0, &nodes_0, globalParams_0);
    step_0(&held_0, &nodes_0, globalParams_0);
    result_0[int(0)] = uint(held_0.count_0);
    int _S2 = globalParams_0->k_0 ^ int(1);
    uint _S3;
    if(ulong(nodes_0.data_0[_S2]) == 0ULL)
    {
        _S3 = 7U;
    }
    else
    {
        _S3 = nodes_0.data_0[_S2]->value_0;
    }
    result_0[int(1)] = _S3;
    result_0[int(2)] = uint(table_0[globalParams_0->k_0].count_0);
    result_0[int(3)] = uint(ulong(table_0[globalParams_0->k_0].first_0) == 0ULL ? int(1) : int(2));
}
