RWTexture1D<float> line_0 : register(u1);

RWTexture2D<float4> image_0 : register(u2);

RWTexture2DArray<uint2> images_0 : register(u3);

RWTexture3D<int4> solid_0 : register(u4);

RasterizerOrderedTexture2D<float4> layers_0 : register(u5);

Buffer<float4> given_0 : register(t0);

RWBuffer<uint> counts_0 : register(u6);

RasterizerOrderedBuffer<int4> totals_0 : register(u7);

float4 shade(float4 at_0 : SV_Position) : SV_Target
{
    int3 p_0 = int3(at_0.xyz);
    uint codes_0[9L];
    uint _S1;
    float _S2 = line_0.Load(p_0.x, _S1);
    codes_0[int(0)] = _S1;
    float4 sum_0 = (float4)_S2;
    uint _S3;
    float4 _S4 = image_0.Load(p_0.xy, _S3);
    codes_0[1L] = _S3;
    float4 sum_1 = sum_0 + _S4;
    float2 _S5 = sum_1.xy;
    uint _S6;
    uint2 _S7 = images_0.Load(p_0, _S6);
    codes_0[2L] = _S6;
    float4 sum_2 = sum_1;
    sum_2.xy = _S5 + float2(_S7);
    uint _S8;
    int4 _S9 = solid_0.Load(p_0, _S8);
    codes_0[3L] = _S8;
    float4 sum_3 = sum_2 + float4(_S9);
    uint _S10;
    float4 _S11 = layers_0.Load(p_0.xy, _S10);
    codes_0[4L] = _S10;
    float4 sum_4 = sum_3 + _S11;
    uint _S12;
    float4 _S13 = given_0.Load(p_0.x, _S12);
    codes_0[5L] = _S12;
    float4 sum_5 = sum_4 + _S13;
    uint _S14;
    uint _S15 = counts_0.Load(p_0.x, _S14);
    codes_0[6L] = _S14;
    float4 sum_6 = sum_5 + float(_S15);
    uint _S16;
    int4 _S17 = totals_0.Load(p_0.x, _S16);
    codes_0[7L] = _S16;
    float4 sum_7 = sum_6 + float4(_S17);
    int2 _S18 = p_0.xy + p_0.yx;
    uint _S19;
    float4 _S20 = image_0.Load(_S18, _S19);
    codes_0[8L] = _S19;
    float4 sum_8 = sum_7 + _S20;
    bool all_0 = true;
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < 9L))
        {
            break;
        }
        all_0 = all_0 && CheckAccessFullyMapped(codes_0[i_0]);
        i_0 = i_0 + 1L;
    }
    float4 _S21;
    if(all_0)
    {
        _S21 = sum_8;
    }
    else
    {
        _S21 = image_0[_S18];
    }
    return _S21;
}
