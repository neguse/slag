// targets: spirv glsl
// The formats of Vulkan have no such numbers.

RWTexture2D<double> depths;
Texture2D<double2> pairs;
RWStructuredBuffer<double> found;

[shader("compute")]
[numthreads(4, 1, 1)]
void read(uint3 id : SV_DispatchThreadID)
{
    found[id.x] = depths[id.xy] + pairs.Load(int3(id)).y;
}
