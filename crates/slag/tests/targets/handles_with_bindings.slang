// targets: wgsl
// Each type of resource that handles name has an array at a binding of its own.

export T getDescriptorFromHandle<T : IOpaqueDescriptor>(DescriptorHandle<T> h)
{
    if (T.kind == DescriptorKind.Sampler)
        return __getDynamicResourceHeap<T>(3)[uint2(h).x];
    else
        return __getDynamicResourceHeap<T>(4)[uint2(h).x];
}

uniform Texture2D<float4>.Handle base;
uniform SamplerState.Handle sampler;
RWStructuredBuffer<float4> colors;

[shader("compute")]
[numthreads(4, 1, 1)]
void shade(uint3 id : SV_DispatchThreadID)
{
    colors[id.x] = base.SampleLevel(sampler, float2(id.xy), 0);
}
