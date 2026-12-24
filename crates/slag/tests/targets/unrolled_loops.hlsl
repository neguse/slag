Texture2D<float4> image_0 : register(t0);

SamplerState taps_0 : register(s0);

StructuredBuffer<int> keys_0 : register(t1);

float4 blur(float2 uv_0 : UV) : SV_Target
{
    return 0.0f + image_0.SampleLevel(taps_0, uv_0, 0.0f, int2(int(-1), int(0))) * 0.25f + image_0.SampleLevel(taps_0, uv_0, 0.0f, (int2)int(0)) * 0.5f + image_0.SampleLevel(taps_0, uv_0, 0.0f, int2(1L, int(0))) * 0.25f;
}

float4 find(float2 uv_1 : UV, nointerpolation int key_0 : KEY) : SV_Target
{
    int found_0;
    if(keys_0[int(0)] == key_0)
    {
        found_0 = int(0);
    }
    else
    {
        if(keys_0[1L] == key_0)
        {
            found_0 = 1L;
        }
        else
        {
            if(keys_0[2L] == key_0)
            {
                found_0 = 2L;
            }
            else
            {
                found_0 = int(-1);
            }
        }
    }
    return (0.0f + image_0.SampleLevel(taps_0, uv_1, 1.0f, int2(int(0), 1L)) + image_0.SampleLevel(taps_0, uv_1, 2.0f, int2(int(0), 2L)) + image_0.SampleLevel(taps_0, uv_1, 2.0f, int2(1L, 2L))) * float(found_0);
}
