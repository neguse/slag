// targets: glsl
// GLSL has images of integers with 64 bits, but no textures of them.

Texture2D<uint64_t> marks;
RWTexture2D<uint64_t> image;
RWStructuredBuffer<uint64_t> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void read(uint3 id : SV_DispatchThreadID)
{
    result[0] = marks.Load(int3(id)) + image[id.xy];
}
