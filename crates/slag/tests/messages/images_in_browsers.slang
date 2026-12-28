// targets: wgsl
[format("rgba16f")]
RWTexture2D<float4> image;

[shader("compute")]
[numthreads(1, 1, 1)]
void twice(uint3 id : SV_DispatchThreadID)
{
    image[id.xy] = image[id.xy] * 2;
}
