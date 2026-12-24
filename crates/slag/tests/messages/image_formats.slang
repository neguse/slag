// targets: wgsl
[format("rgba16")] RWTexture2D<float4> image;

[shader("compute")] [numthreads(1, 1, 1)]
void writes(uint3 id : SV_DispatchThreadID)
{
    image[id.xy] = 1;
}
