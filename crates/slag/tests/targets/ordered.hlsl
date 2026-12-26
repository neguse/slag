RasterizerOrderedTexture2D<float4> layers_0 : register(u1);

RasterizerOrderedStructuredBuffer<uint> counts_0 : register(u2);

RasterizerOrderedByteAddressBuffer bytes_0 : register(u3);

RasterizerOrderedBuffer<float4> totals_0 : register(u4);

float4 blend(float4 color_0 : COLOR, float4 at_0 : SV_Position) : SV_Target
{
    uint2 p_0 = uint2(at_0.xy);
    float4 _S1;
    if(color_0.w == 0.0f)
    {
        _S1 = layers_0[p_0];
    }
    else
    {
        uint _S2 = p_0.x;
        counts_0[_S2] = counts_0[_S2] + 1U;
        bytes_0.Store(4U * p_0.y, counts_0[p_0.x]);
        uint _S3 = p_0.x;
        totals_0[_S3] = totals_0[_S3] + color_0;
        float4 all_0 = layers_0[p_0] * (1.0f - color_0.w) + color_0;
        layers_0[p_0] = all_0;
        _S1 = all_0;
    }
    return _S1;
}
