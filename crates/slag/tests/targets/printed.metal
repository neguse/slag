#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;
#include <metal_logging>

struct GlobalParams_natural_0
{
    int kind_0;
    array<uint, int(1)> pad_0;
    packed_float2 at_0;
};

[[kernel]] void run(uint3 id_0 [[thread_position_in_grid]], long device* large_0 [[buffer(1)]], packed_ulong2 device* pairs_0 [[buffer(2)]], GlobalParams_natural_0 constant* globalParams_0 [[buffer(0)]])
{
    os_log_default.log("start\n");
    os_log_default.log("%d %u %x %c, 100%%", globalParams_0->kind_0, globalParams_0->kind_0 == int(1), int(1), globalParams_0->kind_0);
    short _S2 = short(globalParams_0->kind_0);
    os_log_default.log("%5.2f %e|%-8d|%d", float2(globalParams_0->at_0).x, half(float2(globalParams_0->at_0).y), globalParams_0->kind_0, _S2);
    os_log_default.log("%ld %ld %ld %lx", large_0[int(0)], large_0[int(1)], large_0[int(2)], large_0[int(3)]);
    os_log_default.log("%v2lu %v2lu", ulong2(pairs_0[int(0)]), ulong2(pairs_0[int(1)]));
    os_log_default.log("%v3hlu %v3hld %v2hlf %1.3v2hf", id_0, int3(id_0), float2(globalParams_0->at_0), half2(float2(globalParams_0->at_0)));
    os_log_default.log("%v2hld %v2hlx", int2(float2(globalParams_0->at_0) > float2(1.0f)), uint2(int2(globalParams_0->kind_0)));
    os_log_default.log("%v2hd %v2hx", short2(_S2), ushort2(short2(_S2)));
    os_log_default.log("%d %f", globalParams_0->kind_0, float2(globalParams_0->at_0).x);
    os_log_default.log("kind is %d\n", globalParams_0->kind_0);
    os_log_default.log("100%% is %d\n", int(uint(globalParams_0->kind_0) + 1U));
    os_log_default.log("same");
}
