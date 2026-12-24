Texture2D image;
SamplerState taps;
StructuredBuffer<int> keys;

static const int WIDTH = 3;
static const float weights[WIDTH] = { 0.25, 0.5, 0.25 };

// Every target wants constants for the offsets of a lookup.
[shader("fragment")]
float4 blur(float2 uv : UV) : SV_Target
{
    float4 sum = 0;
    [ForceUnroll]
    for (int i = 0; i < WIDTH; i++)
        sum += image.SampleLevel(taps, uv, 0, int2(i - WIDTH / 2, 0)) * weights[i];
    return sum;
}

// The first loop can end early, and in the second one the end depends on the round of another loop.
[shader("fragment")]
float4 find(float2 uv : UV, nointerpolation int key : KEY) : SV_Target
{
    int found = -1;
    [ForceUnroll]
    for (int i = 0; i < 3; i++)
    {
        if (keys[i] == key)
        {
            found = i;
            break;
        }
    }
    float4 sum = 0;
    [ForceUnroll]
    for (int i = 1; i < 3; i++)
    {
        [ForceUnroll]
        for (int k = 0; k < i; k++)
            sum += image.SampleLevel(taps, uv, i, int2(k, i));
    }
    return sum * found;
}
