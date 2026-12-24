#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Node_0
{
    int device* next_0;
    float2 at_0;
};

struct Node_1
{
    int device* next_1;
    float2 at_1;
};

struct Push_0
{
    int device* data_0;
    Node_1 device* nodes_0;
    int count_0;
};

struct Pair_0
{
    array<Node_0, int(2)> nodes_1;
    int count_1;
};

int device* x24init_0(ulong val_0)
{
    return ((int device*)val_0);
}

array<Node_0, int(3)> chain_0()
{
    return array<Node_0, int(3)>{ Node_0{ ((int device*)0), float2(1.0f) }, Node_0{ ((int device*)0), float2(2.0f) }, Node_0{ x24init_0(16ULL), float2(3.0f) } };
}

bool x3Dx3D_0(int device* p1_0, int device* p2_0)
{
    return ulong(p1_0) == ulong(p2_0);
}

int read_0(int device* p_0)
{
    int _S1;
    if(x3Dx3D_0(p_0, ((int device*)0)))
    {
        _S1 = int(-1);
    }
    else
    {
        _S1 = *p_0;
    }
    return _S1;
}

__attribute__((noinline))
int device* pick_0(int n_0, Push_0 constant* push_0)
{
    if(n_0 > int(3))
    {
        return ((int device*)0);
    }
    return (push_0->data_0 + n_0);
}

__attribute__((noinline))
Node_0 lonely_0()
{
    return Node_0{ ((int device*)0), float2(1.0f) };
}

[[kernel]] void compute_main(uint3 id_0 [[thread_position_in_grid]], Push_0 constant* push_0 [[buffer(0)]], int device* numbers_0 [[buffer(1)]])
{
    Pair_0 pair_0 = Pair_0{};
    int device* last_0 = ((int device*)0);
    array<Node_0, int(3)> chain_1;
    chain_1 = chain_0();
    array<Node_0, int(3)> list_0 = array<Node_0, int(3)>{};
    int device* p_1;
    int device* n_1;
    if(id_0.x > 2U)
    {
        int device* p_2 = push_0->data_0;
        Node_1 device* _S3 = (push_0->nodes_0 + int(1));
        int device* n_2 = _S3->next_1;
        Node_0 _S4 = Node_0{ n_2, _S3->at_1 };
        list_0[id_0.y] = _S4;
        pair_0.nodes_1[int(1)] = _S4;
        last_0 = p_2;
        p_1 = p_2;
        n_1 = n_2;
    }
    else
    {
        p_1 = ((int device*)0);
        n_1 = ((int device*)0);
    }
    numbers_0[int(0)] = read_0(p_1) + read_0(n_1) + read_0(list_0[id_0.z].next_0);
    numbers_0[int(1)] = read_0(pick_0(push_0->count_0, push_0)) + read_0(lonely_0().next_0) + read_0(((int device*)0));
    numbers_0[int(2)] = read_0(pair_0.nodes_1[id_0.x].next_0) + read_0(last_0);
    numbers_0[int(3)] = read_0(chain_1[id_0.x].next_0) + int(chain_1[id_0.y].at_0.y);
    Node_1 device* _S5 = (push_0->nodes_0 + int(0));
    _S5->next_1 = ((int device*)0);
    _S5->at_1 = float2(0.0f);
    (push_0->nodes_0 + int(2))->next_1 = ((int device*)0);
}
