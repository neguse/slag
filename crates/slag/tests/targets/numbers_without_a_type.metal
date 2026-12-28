#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

[[kernel]] void main_0(uint3 id_0 [[thread_position_in_grid]], uint device* result_0 [[buffer(0)]])
{
    *(packed_uint2 device*)((uchar device*)result_0 + id_0.x) = as_type<uint2>(81985529216486895ULL);
    *(packed_uint2 device*)((uchar device*)result_0 + id_0.y) = as_type<uint2>(0ULL);
    *(packed_uint2 device*)((uchar device*)result_0 + id_0.z) = uint2(0U, 3219128320U);
}
