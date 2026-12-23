// targets: spirv
// Memory orders, also through functions of the library, and sums of small floats.

RWStructuredBuffer<Atomic<int>> a;
RWStructuredBuffer<uint> b;
RWStructuredBuffer<half2> h;
RWByteAddressBuffer raw;
groupshared Atomic<uint> g;
uniform Atomic<uint>* p;

[shader("compute")]
[numthreads(4, 1, 1)]
void orders(uint3 id : SV_DispatchThreadID)
{
    uint i = id.x;
    int x = a[i].load(MemoryOrder.Acquire);
    a[i].store(x + 1, MemoryOrder.Release);
    x += a[i].compareExchange(x, 3, MemoryOrder.AcquireRelease, MemoryOrder.Acquire);
    x += a[i].increment(MemoryOrder.AcquireRelease);
    g.reduceMax(i, MemoryOrder.AcquireRelease);
    b[i] = g.exchange(x) + p.add(2, MemoryOrder.Release);
    __atomic_add(b[i], 2, MemoryOrder.Acquire);
    b[i + 1] = __atomic_decrement(b[i]);
    half2 old = __atomic_add(h[i], half2(1, 2));
    h[i + 1] = old;
    half y;
    raw.InterlockedAddF16(4, half(2), y);
    h[i + 2].x = y;
    raw.InterlockedAddF16Emulated(8 + i, half(2), y);
    h[i + 3].x = y;
    b[i + 2] = raw._NvInterlockedAddFp16x2(12, b[i + 3]);
}
