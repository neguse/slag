#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;
#include <metal_logging>

struct Node_0
{
    Node_0 device* next_0;
    int value_0;
};

struct GlobalParams_0
{
    Node_0 device* first_0;
};

struct Node_1
{
    Node_0 device* next_1;
    int value_1;
};

[[kernel]] void compute_main(GlobalParams_0 constant* globalParams_0 [[buffer(0)]])
{
    os_log_default.log("%p: %d", globalParams_0->first_0, globalParams_0->first_0->value_0);
    os_log_default.log("%p", globalParams_0->first_0->next_0);
    os_log_default.log("%p", ((Node_0 device*)0));
    os_log_default.log("%p", ((Node_1 device*)0));
}
