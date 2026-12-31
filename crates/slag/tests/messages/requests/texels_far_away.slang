Texture2D<float> image;
SamplerState plain;
RWStructuredBuffer<float> output;

[shader("fragment")]
void paint(float2 uv : UV)
{
    uint status;
    output[0] = image.GatherRed(plain, uv, int2(9), status).x;
}
