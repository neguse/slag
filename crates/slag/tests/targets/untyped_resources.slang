// targets: spirv glsl
// One place of the host is a resource of several types.
[vk::binding(0, 1)] __DynamicResource<__DynamicResourceKind.General> resources[];
[vk::binding(1, 1)] __DynamicResource<__DynamicResourceKind.Sampler> samplers[];
[vk::binding(0, 0)] __DynamicResource single;
RWStructuredBuffer<float4> result;

float4 first(__DynamicResource from)
{
    return from.as<StructuredBuffer<float4>>()[0];
}

[shader("compute")]
[numthreads(4, 1, 1)]
void computeMain(uint3 id: SV_DispatchThreadID)
{
    Texture2D<float4> color = resources[id.x];
    RWTexture2D<float4> written = resources[NonUniformResourceIndex(id.y)].as<RWTexture2D<float4>>();
    SamplerState filter = samplers[1].as<SamplerState>();
    float4 c = color.SampleLevel(filter, float2(id.xy), 0) + first(resources[id.z]);
    written[id.xy] = c;
    result[id.x] = c + first(single);
}
