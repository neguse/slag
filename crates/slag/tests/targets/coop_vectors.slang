// targets: spirv hlsl glsl
// Cooperative vectors in each kind of memory, and what a shader computes with them.

ByteAddressBuffer weights;
RWByteAddressBuffer bytes;
globallycoherent RWByteAddressBuffer seen;
RWStructuredBuffer<float> list;
groupshared float shared_list[64];

struct Layer
{
    CoopVec<float, 8> scale;
    CoopVec<half, 6> small;
}

CoopVec<float, N> activate<let N : int>(CoopVec<float, N> x)
{
    let leaky = max(x, x * 0.25);
    return clamp(leaky, CoopVec<float, N>(-1.0), CoopVec<float, N>(6.0));
}

[noinline]
void change(inout Layer layer, uint at)
{
    layer.scale[at] += 1.0;
    layer.small = layer.small + CoopVec<half, 6>(0.5h);
}

[shader("compute")]
[numthreads(8, 1, 1)]
void run(uint3 id: SV_DispatchThreadID)
{
    let x = CoopVec<float, 8>.load(weights, 32);
    Layer layer;
    layer.scale = activate(x) / CoopVec<float, 8>(2.0) - x;
    layer.small = CoopVec<half, 6>(1.0h, 2.0h, 3.0h, 4.0h, 5.0h, half(id.x));
    change(layer, id.x & 7);

    layer.scale.store(bytes, 64);
    layer.small.store(bytes, 128);
    (-x).store(seen, 0);
    exp(x).store(list, 16);

    // Integers divide and compare element by element.
    let whole = CoopVec<int, 8>(x);
    (whole % CoopVec<int, 8>(3)).store(bytes, 256);
    list[0] = whole.lessThan(CoopVec<int, 8>(3)) ? layer.scale[id.x & 7] : layer.small[2];

    if (id.x == 0)
        tanh(x).store(shared_list, 64);
    GroupMemoryBarrierWithGroupSync();
    let back = coopVecLoadGroupshared<8, float>(shared_list, 64);
    list[1] = back[3];

    // The table is a constant, but the index is not.
    let table = CoopVec<float, 8>(1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0);
    list[2] = table[id.x & 7];
}
