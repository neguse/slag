RWTexture2D<float4> named_0 : register(u0);

RWTexture2D<float4> many_0[2L] : register(u1);

RWTexture2D<float4> plain_0 : register(u3);

RWTexture2D<unorm float4> positive_0 : register(u4);

RWTexture2D<snorm float4> signed_0 : register(u5);

ByteAddressBuffer ids_0 : register(t0);

[shader("compute")]
[numthreads(1, 1, 1)]
void main_cs()
{
    uint2 _S1 = ids_0.Load3(0U).xy;
    named_0[_S1] = (float4)0.0f;
    many_0[1L][_S1] = (float4)0.0f;
    plain_0[_S1] = (float4)0.0f;
    positive_0[_S1] = (float4)0.0f;
    signed_0[_S1] = (float4)0.0f;
}
