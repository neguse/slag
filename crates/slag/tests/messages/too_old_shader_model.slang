// targets: hlsl-5.0
// What HLSL has only for the compiler that came with shader model 6.0, or for arrays of resources since 5.1.
struct Block
{
    float4 color;
};

ConstantBuffer<Block> blocks[2];
Texture2D<float4> images[];
RWByteAddressBuffer bytes;
RWStructuredBuffer<float> sums;
RWStructuredBuffer<float4> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID, uint lanes : SV_WaveLaneCount)
{
    uint64_t wide = id.x;
    wide *= wide;
    bytes.Store<double>(0, id.y);
    double value = bytes.Load<double>(8);
    float old;
    InterlockedCompareExchangeFloatBitwise(sums[0], 0, 1, old);
    result[0] = blocks[1].color + images[2][id.xy] + float(wide >> 32) + float(value) + old * lanes;
}
