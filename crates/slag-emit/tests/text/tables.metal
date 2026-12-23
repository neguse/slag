#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

constant array<array<int, int(3)>, int(2)> table_0 = array<array<int, int(3)>, int(2)>{ array<int, int(3)>{ int(1), int(2), int(3) }, array<int, int(3)>{ int(4), int(5), int(6) } };

[[kernel]] void main_cs(uint groupIndex_0 [[thread_index_in_threadgroup]], int device* out_0 [[buffer(0)]])
{
    out_0[groupIndex_0 % 4U] = table_0[groupIndex_0 % 2U][groupIndex_0 % 3U];
}
