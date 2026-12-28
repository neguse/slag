#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

[[kernel]] void choose(uint3 id_0 [[thread_position_in_grid]], const long device* wide_0 [[buffer(0)]], const ushort device* narrow_0 [[buffer(1)]], const ulong device* kinds_0 [[buffer(2)]], int device* result_0 [[buffer(3)]])
{
    uint i_0 = id_0.x;
    switch(wide_0[i_0])
    {
    case 1LL:
    case -7LL:
        {
            result_0[int(0)] = int(1);
            break;
        }
    case 4294967296LL:
        {
            result_0[int(0)] = int(2);
            break;
        }
    default:
        {
            result_0[int(0)] = int(3);
            break;
        }
    }
    switch(narrow_0[i_0])
    {
    case ushort(65535):
        {
            result_0[int(1)] = int(1);
            break;
        }
    case ushort(2):
        {
            result_0[int(1)] = int(2);
            break;
        }
    default:
        {
            break;
        }
    }
    switch(kinds_0[i_0])
    {
    case 1ULL:
        {
            result_0[int(2)] = int(1);
            break;
        }
    case 21474836480ULL:
        {
            result_0[int(2)] = int(2);
            break;
        }
    default:
        {
            break;
        }
    }
}
