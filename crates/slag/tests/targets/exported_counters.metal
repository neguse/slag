#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

uint add(uint device* counts_0, uint i_0)
{
    uint old_0 = atomic_fetch_add_explicit((atomic_uint device*)&counts_0[i_0], 1U, memory_order_relaxed);
    return old_0;
}

void append(packed_float2 device* found_elements_0, uint device* found_counter_0, float2 at_0)
{
    uint _S1 = atomic_fetch_add_explicit((atomic_uint device*)&found_counter_0[0U], 1U, memory_order_relaxed);
    found_elements_0[_S1] = at_0;
}

uint drawn(texture2d<uint, access::read_write> counts_1, uint2 at_1)
{
    uint old_1 = counts_1.atomic_fetch_max(at_1, uint4(at_1.x)).x;
    return old_1;
}
