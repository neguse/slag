RWTexture2DMS<float4, 4> image_0 : register(u0);

RWTexture2DMSArray<uint, 4> numbers_0 : register(u1);

RWStructuredBuffer<float4> result_0 : register(u2);

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id_0 : SV_DispatchThreadID)
{
    result_0[int(0)] = image_0.sample[1L][int2(id_0.xy) + int2(1L, int(-1))];
    uint status_0;
    float4 _S1 = image_0.Load(int2(id_0.xy) + int2(id_0.yx), int(id_0.z), status_0);
    result_0[1L] = _S1;
    uint _S2;
    if(CheckAccessFullyMapped(status_0))
    {
        _S2 = numbers_0.sample[2L][int3(id_0) + int3(1L, int(0), 2L)];
    }
    else
    {
        _S2 = 0U;
    }
    result_0[2L] = (float4)float(_S2);
}
