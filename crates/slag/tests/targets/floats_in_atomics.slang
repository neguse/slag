// targets: hlsl dxil
// Direct3D can move floats atomically, although it calculates only with integers there.

RWStructuredBuffer<Atomic<float>> places;
RWByteAddressBuffer raw;
RWTexture2D<float> image;
groupshared Atomic<float> shared_place;

[shader("compute")]
[numthreads(4, 1, 1)]
void move(uint i : SV_GroupIndex)
{
    float sum = places[i].load();
    places[i + 1].store(sum);
    sum += places[i].exchange(1.5);
    sum += places[i].compareExchange(0.5, 2.5);
    shared_place.store(sum);
    sum += shared_place.load();
    float old;
    raw.InterlockedExchangeFloat(4 * i, sum, old);
    sum += old;
    raw.InterlockedCompareExchangeFloatBitwise(4 * i, sum, 1, old);
    sum += old;
    InterlockedExchange(image[uint2(i)], sum, old);
    places[i + 2].store(sum + old);
}
