// targets: wgsl
StructuredBuffer<Sampler2D.Handle> pictures;
RWStructuredBuffer<float4> colors;

[shader("compute")]
[numthreads(4, 1, 1)]
void gather(uint3 id : SV_DispatchThreadID)
{
    colors[id.x] = pictures[id.x].SampleLevel(float2(0.5), 0);
}
