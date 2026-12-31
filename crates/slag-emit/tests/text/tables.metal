#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

constant array<array<int, int(3)>, int(2)> table_0 = array<array<int, int(3)>, int(2)>{ array<int, int(3)>{ int(1), int(2), int(3) }, array<int, int(3)>{ int(4), int(5), int(6) } };

[[kernel]] void main_cs(int device* out_0 [[buffer(0)]], const uint device* ids_0 [[buffer(1)]])
{
    uint _S2 = *(const uint device*)((const uchar device*)ids_0 + 0U);
    out_0[_S2 % 4U] = table_0[_S2 % 2U][_S2 % 3U];
}
