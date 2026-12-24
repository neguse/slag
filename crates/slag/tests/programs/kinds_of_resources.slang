// What generic code learns about the resource that it is made for.
bool is<T : IOpaqueDescriptor>(DescriptorKind kind, DescriptorAccess access)
{
    return T.kind == kind && T.descriptorAccess == access;
}

void show(String name, bool holds) { printf("%s %d\n", name, int(holds)); }

void main()
{
    show("texture", is<Texture2D>(DescriptorKind.Texture, DescriptorAccess.Read));
    show("image", is<RWTexture2D<float4>>(DescriptorKind.Texture, DescriptorAccess.ReadWrite));
    show("buffer", is<StructuredBuffer<int>>(DescriptorKind.Buffer, DescriptorAccess.Read));
    show("list", is<AppendStructuredBuffer<int>>(DescriptorKind.Buffer, DescriptorAccess.ReadWrite));
    // Nobody reads or writes through a sampler.
    show("sampler", is<SamplerState>(DescriptorKind.Sampler, DescriptorAccess.Unknown));
    show("comparison", is<SamplerComparisonState>(DescriptorKind.Sampler, DescriptorAccess.Unknown));
}
