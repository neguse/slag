#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Histogram_0
{
    int total_0;
    array<int, int(8)> lanes_0;
};

struct Histogram_1
{
    int total_1;
    array<int, int(8)> lanes_1;
};

[[kernel]] void tally(uint i_0 [[thread_index_in_threadgroup]], Histogram_1 device* histograms_0 [[buffer(0)]], int device* result_0 [[buffer(1)]])
{
    threadgroup int hits_0;
    threadgroup array<int, int(4)> bits_0;
    threadgroup Histogram_0 sums_0;
    int i_1 = int(i_0);
    atomic_fetch_add_explicit((atomic_int threadgroup*)&hits_0, int(1), memory_order_relaxed);
    atomic_fetch_add_explicit((atomic_int threadgroup*)&hits_0, int(1), memory_order_relaxed);
    atomic_fetch_or_explicit((atomic_int threadgroup*)&bits_0[i_1 / int(32) % int(4)], int(1) << (i_1 % int(32)), memory_order_relaxed);
    int lane_0 = i_1 % int(8);
    atomic_fetch_add_explicit((atomic_int threadgroup*)&sums_0.total_0, int(1), memory_order_relaxed);
    atomic_fetch_add_explicit((atomic_int threadgroup*)&sums_0.lanes_0[lane_0], int(1), memory_order_relaxed);
    int lane_1 = i_1 % int(8);
    atomic_fetch_add_explicit((atomic_int device*)&histograms_0[int(1)].total_1, int(1), memory_order_relaxed);
    atomic_fetch_add_explicit((atomic_int device*)&histograms_0[int(1)].lanes_1[lane_1], int(1), memory_order_relaxed);
    atomic_fetch_add_explicit((atomic_int device*)&result_0[int(0)], int(1), memory_order_relaxed);
    threadgroup_barrier(mem_flags::mem_threadgroup);
    result_0[i_1 + int(1)] = hits_0 + bits_0[int(0)] + sums_0.total_0;
}
