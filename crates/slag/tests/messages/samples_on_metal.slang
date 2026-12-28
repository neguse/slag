// targets: metal
RWTexture2DMS<uint> image;

[shader("compute")]
[numthreads(1, 1, 1)]
void fill(uint3 id : SV_DispatchThreadID)
{
    image[id.xy, 1] = 2;
}
