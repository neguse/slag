// targets: metal
// On Metal no number finds a resource.

static Texture2D<float4> colors = ResourceDescriptorHeap[3];
static SamplerState smooth = SamplerDescriptorHeap[4];

[shader("fragment")]
float4 shade(float2 uv : UV) : SV_Target
{
    return colors.Sample(smooth, uv);
}
