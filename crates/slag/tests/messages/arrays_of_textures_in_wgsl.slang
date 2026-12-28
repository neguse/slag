// targets: wgsl
Texture2D images[4];
SamplerState samplers[2];

[shader("fragment")]
float4 picks(float2 at : AT, uint k : LAYER) : SV_Target
{
    return images[k].SampleLevel(samplers[1], at, 0);
}
