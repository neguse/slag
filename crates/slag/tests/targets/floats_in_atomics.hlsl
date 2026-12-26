groupshared float shared_place_0;

RWStructuredBuffer<float> places_0 : register(u0);

RWByteAddressBuffer raw_0 : register(u1);

RWTexture2D<float> image_0 : register(u2);

void RWByteAddressBuffer_InterlockedCompareExchangeFloatBitwise_0(uint byteAddress_0, float compareValue_0, float value_0, out float outOriginalValue_0)
{
    uint _S1;
    raw_0.InterlockedCompareExchange(byteAddress_0, asuint(compareValue_0), asuint(value_0), _S1);
    outOriginalValue_0 = asfloat(_S1);
}

[shader("compute")]
[numthreads(4, 1, 1)]
void move(uint i_0 : SV_GroupIndex)
{
    float sum_0;
    InterlockedCompareExchangeFloatBitwise(places_0[i_0], 0.0f, 0.0f, sum_0);
    float _S2;
    InterlockedExchange(places_0[i_0 + 1U], sum_0, _S2);
    float _S3;
    InterlockedExchange(places_0[i_0], 1.5f, _S3);
    float sum_1 = sum_0 + _S3;
    float _S4;
    InterlockedCompareExchangeFloatBitwise(places_0[i_0], 0.5f, 2.5f, _S4);
    float sum_2 = sum_1 + _S4;
    float _S5;
    InterlockedExchange(shared_place_0, sum_2, _S5);
    float _S6;
    InterlockedCompareExchangeFloatBitwise(shared_place_0, 0.0f, 0.0f, _S6);
    float sum_3 = sum_2 + _S6;
    uint _S7 = 4U * i_0;
    float _S8;
    raw_0.InterlockedExchangeFloat(_S7, sum_3, _S8);
    float old_0 = _S8;
    float sum_4 = sum_3 + old_0;
    RWByteAddressBuffer_InterlockedCompareExchangeFloatBitwise_0(_S7, sum_4, 1.0f, old_0);
    float sum_5 = sum_4 + old_0;
    float _S9;
    InterlockedExchange(image_0[(uint2)i_0], sum_5, _S9);
    old_0 = _S9;
    float _S10;
    InterlockedExchange(places_0[i_0 + 2U], sum_5 + old_0, _S10);
}
