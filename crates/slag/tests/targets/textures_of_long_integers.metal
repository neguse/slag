#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

[[kernel]] void draw(uint3 id_0 [[thread_position_in_grid]], texture2d<ulong, access::read_write> nearest_0 [[texture(0)]], texture2d_array<ulong, access::read_write> farthest_0 [[texture(1)]], texture2d<ulong, access::read> before_0 [[texture(2)]], texture2d<ulong, access::read_write> after_0 [[texture(3)]], packed_uint2 device* result_0 [[buffer(0)]])
{
    ulong surface_0 = (ulong(id_0.z) << 32ULL) | ulong(id_0.x);
    nearest_0.atomic_max(id_0.xy, ulong4(surface_0));
    farthest_0.atomic_min(id_0.xy, id_0.z, ulong4(surface_0));
    ulong old_0 = before_0.read(id_0.xy).x;
    if(old_0 > surface_0)
    {
        after_0.fence();
        after_0.write(ulong4(old_0, 0ULL, 0ULL, 0ULL), id_0.yx);
        after_0.fence();
    }
    result_0[id_0.x] = uint2(uint(old_0), uint(after_0.read(id_0.xy).x >> 32ULL));
}
