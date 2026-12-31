Texture2D<float> image;
SamplerState plain;
RWStructuredBuffer<float> output;

[shader("fragment")]
void paint(float2 uv : UV)
{
    TextureFootprint2D print = image.queryFootprintCoarse(2, plain, uv);
    output[0] = print.lod;
    uint status;
    output[1] = image.GatherRed(plain, uv, int2(1), status).x;
}
