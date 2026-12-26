// targets: hlsl dxil
// Direct3D reads such texels only one by one.

Texture2D<uint64_t> ids;
SamplerState nearest;
RWStructuredBuffer<uint64_t> found;

[shader("compute")]
[numthreads(4, 1, 1)]
void read(uint3 id : SV_DispatchThreadID)
{
    found[id.x] = ids.Gather(nearest, float2(id.xy) / 256).w + ids.Load(int3(id));
}
