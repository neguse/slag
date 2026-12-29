#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Counter_0
{
    int next_1;
    int step_0;
};

struct Range_0
{
    float low_0;
    float high_0;
};

int next_0(Counter_0 thread* counter_0)
{
    counter_0->next_1 = int(uint(counter_0->next_1) + uint(counter_0->step_0));
    return counter_0->next_1;
}

[[kernel]] void run(uint3 id_0 [[thread_position_in_grid]], float device* result_0 [[buffer(0)]])
{
    Range_0 range_0 = Range_0{ 0.0f, 1.0f };
    Counter_0 counter_0 = Counter_0{ int(7), int(2) };
    if(id_0.x > 3U)
    {
        int _S2 = next_0(&counter_0);
        range_0.low_0 = float(_S2);
    }
    uint _S3 = id_0.x;
    float _S4 = range_0.low_0 + range_0.high_0;
    int _S5 = next_0(&counter_0);
    result_0[_S3] = _S4 + float(_S5);
}
